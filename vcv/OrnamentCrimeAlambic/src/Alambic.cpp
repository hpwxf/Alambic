#include <algorithm>
#include <array>
#include <atomic>
#include <cassert>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <string>
#include <vector>

#include <osdialog.h>

#include "oc_vcv_ffi.h"
#include "plugin.hpp"

namespace {

// Panel layout constants. These mirror the panel counts baked into the ABI
// (`oc_engine_cv_channels()` and friends); `Alambic`'s constructor asserts
// they still agree, so a future change to `oc-core`'s panel shape fails loudly
// here instead of silently misrouting a jack.
constexpr int kCvChannels = 4;
constexpr int kTriggerChannels = 4;
constexpr int kEncoders = 2;
constexpr int kButtons = 4;

// A trigger input is considered high above this voltage. Rack has no single
// fixed convention for gate/trigger thresholds; 1 V matches the level most
// Eurorack sequencers and the `oc-core` firmware's own debouncer expect.
constexpr float kTriggerHighVolts = 1.f;

// The engine is ticked at roughly this rate regardless of the audio sample
// rate, matching the firmware's own 1 kHz main loop (`oc-firmware`).
constexpr double kTickIntervalMicros = 1000.0;

// A physical rotary encoder has no end stop, so each encoder is a knob whose
// parameter has infinite bounds: Rack then lets it turn for ever (the knob
// widget wraps its drawn angle), where a bounded knob would stop at one end
// and leave the applet unable to go further. Only the knob's *movement*
// between two process() calls stands in for detents, never its absolute
// position. `kDetentsPerUnit` sets how many detents one unit of parameter
// value is worth; Rack moves an unbounded knob one unit per 2 pi of drag, so
// 40 keeps about the feel the bounded knob had (32 detents over its 2.4-unit
// equivalent turn). It is an interaction choice, not a behavioural one: every
// detent still goes through the same `oc_engine_encoder()` call the
// hardware's quadrature decoder makes.
constexpr float kDetentsPerUnit = 40.f;

// Framebuffer geometry, mirrored from `oc_core::framebuffer` (128x64, 1bpp,
// 8-row pages) purely to know how to unpack the bytes
// `oc_engine_framebuffer_copy` writes; no pixel decisions are made here, only byte-to-bit unpacking.
constexpr int kScreenWidth = 128;
constexpr int kScreenHeight = 64;
constexpr size_t kFrameBytes = kScreenWidth * kScreenHeight / 8;

} // namespace

struct Alambic : Module {
    enum ParamId {
        LEFT_ENCODER_PARAM,
        RIGHT_ENCODER_PARAM,
        LEFT_BUTTON_PARAM,
        RIGHT_BUTTON_PARAM,
        UP_PARAM,
        DOWN_PARAM,
        PARAMS_LEN
    };
    enum InputId {
        CV1_INPUT,
        CV2_INPUT,
        CV3_INPUT,
        CV4_INPUT,
        TR1_INPUT,
        TR2_INPUT,
        TR3_INPUT,
        TR4_INPUT,
        INPUTS_LEN
    };
    enum OutputId { A_OUTPUT, B_OUTPUT, C_OUTPUT, D_OUTPUT, OUTPUTS_LEN };
    enum LightId { LIGHTS_LEN };

    // Owned by this module; created in the constructor, released in the
    // destructor. `OcEngine` is an opaque type on the C++ side -- only the
    // Rust side of the ABI ever looks inside it.
    OcEngine *engine = nullptr;

    // Accumulates fractional microseconds between process() calls so that
    // oc_engine_tick() is called at a fixed ~1 kHz regardless of the host's
    // sample rate (44.1 kHz to 192 kHz per the project's requirements).
    double microsAccumulator = 0.0;
    uint64_t totalMicros = 0;

    // Previous knob reading for each encoder, to turn absolute knob position
    // into a delta since the last process() call. Unprimed until the first
    // reading: an endless knob keeps whatever value it reached in the saved
    // patch, so measuring the first move from zero would replay that whole
    // distance as a burst of detents.
    float encoderPrev[kEncoders] = {};
    bool encoderPrimed = false;
    // Fractional part of the detent count not yet reported, carried over so
    // slow turns still eventually produce a detent instead of always
    // rounding to zero.
    float encoderRemainder[kEncoders] = {};

    // Ticks left to hold UP and DOWN down together, so the app menu's chord
    // can be triggered from the context menu.
    //
    // The hardware gesture is two thumbs on two buttons; a mouse has only one
    // pointer, and Rack's momentary buttons cannot be latched, so there is no
    // way to press both from the panel. This counter is the module's stand-in
    // for that gesture. It must outlast the core's debounce window (three
    // ticks) with room to spare, hence ten.
    //
    // Atomic: the context menu sets it on Rack's UI thread while process()
    // counts it down on the audio thread (journal/D-015, R4).
    std::atomic<int> chordTicks{0};
    static constexpr int kChordHoldTicks = 10;

    // Requests the app-menu chord on the next few ticks.
    void requestAppMenu() { chordTicks.store(kChordHoldTicks, std::memory_order_relaxed); }

    // The same for both encoder switches: their chord opens the page SETUP
    // names, on an applet's screen (journal/D-075).
    std::atomic<int> encoderChordTicks{0};

    // Requests the encoders' chord on the next few ticks.
    void requestEncoderChord() {
        encoderChordTicks.store(kChordHoldTicks, std::memory_order_relaxed);
    }

    Alambic() {
        // A mismatch here would mean this widget's port/param layout no
        // longer matches the ABI it was written against; fail immediately
        // rather than silently reading or writing the wrong channel.
        assert(oc_engine_cv_channels() == kCvChannels);
        assert(oc_engine_trigger_channels() == kTriggerChannels);
        assert(oc_engine_encoders() == kEncoders);
        assert(oc_engine_buttons() == kButtons);
        assert(oc_engine_framebuffer_len() == kFrameBytes);

        config(PARAMS_LEN, INPUTS_LEN, OUTPUTS_LEN, LIGHTS_LEN);
        // Infinite bounds make the knobs endless (see `kDetentsPerUnit`).
        // The tooltips name the panel's controls only: what each one does
        // depends on the screen and the applet shown (README, "The panel").
        configParam(LEFT_ENCODER_PARAM, -INFINITY, INFINITY, 0.f, "Left encoder");
        configParam(RIGHT_ENCODER_PARAM, -INFINITY, INFINITY, 0.f, "Right encoder");
        configButton(LEFT_BUTTON_PARAM, "Left encoder switch");
        configButton(RIGHT_BUTTON_PARAM, "Right encoder switch");
        configButton(UP_PARAM, "Up");
        configButton(DOWN_PARAM, "Down");

        configInput(CV1_INPUT, "CV 1");
        configInput(CV2_INPUT, "CV 2");
        configInput(CV3_INPUT, "CV 3");
        configInput(CV4_INPUT, "CV 4");
        configInput(TR1_INPUT, "Trigger 1");
        configInput(TR2_INPUT, "Trigger 2");
        configInput(TR3_INPUT, "Trigger 3");
        configInput(TR4_INPUT, "Trigger 4");

        configOutput(A_OUTPUT, "A");
        configOutput(B_OUTPUT, "B");
        configOutput(C_OUTPUT, "C");
        configOutput(D_OUTPUT, "D");

        engine = oc_engine_new();
    }

    ~Alambic() override {
        // A null `engine` (construction panicked, see oc_engine_new's own
        // documentation) is a defined no-op on the Rust side.
        oc_engine_free(engine);
    }

    // Rack's "Initialize" action (right-click menu, or Ctrl+I). The default
    // implementation resets every parameter to its configured default, which
    // is still wanted here (it puts the encoders/buttons back at rest), so it
    // is called before handing off to the engine, which replays its own boot
    // splash screen (name, version, and the border tracing itself around the
    // screen) before resuming normal execution -- exactly what a power cycle
    // would show.
    void onReset(const ResetEvent &e) override {
        Module::onReset(e);
        oc_engine_reset(engine);

        // The knob-as-encoder tracking below is this widget's own state, not
        // a Rack parameter, so `Module::onReset` above cannot touch it; left
        // stale, the next process() call would see a jump from the old knob
        // reading to its just-reset default and report a spurious detent
        // burst.
        encoderPrimed = false;
    }

    // The module's settings (calibration, preferences) and its patches
    // (journal/D-060) live in Rack's patch: Rack has no flash, and a patch
    // is what a Rack user expects to carry a module's state. The bytes are
    // the core's own formats (journal/D-028), base64-encoded; the core
    // decides what they mean and refuses anything it cannot decode, so a
    // damaged or foreign patch just keeps the defaults. Loading the patches
    // also loads the one last loaded or saved, as the module does at
    // power-up. "Initialize" (onReset) keeps both, as a power cycle keeps the
    // module's.
    //
    // Rack calls dataToJson on its UI thread while process() may be ticking
    // the engine on the audio thread (dataFromJson runs with Rack's engine
    // locked exclusively): the ABI serialises the calls itself, so what is
    // saved is whole (journal/D-015, R4).
    json_t *dataToJson() override {
        json_t *root = json_object();
        std::vector<uint8_t> bytes(oc_engine_settings_max_len());
        const size_t len = oc_engine_settings_save(engine, bytes.data(), bytes.size());
        if (len > 0) {
            json_object_set_new(root, "settings",
                                json_string(string::toBase64(bytes.data(), len).c_str()));
        }
        std::vector<uint8_t> patches(oc_engine_patches_max_len());
        const size_t patchesLen = oc_engine_patches_save(engine, patches.data(), patches.size());
        if (patchesLen > 0) {
            json_object_set_new(root, "patches",
                                json_string(string::toBase64(patches.data(), patchesLen).c_str()));
        }
        return root;
    }

    void dataFromJson(json_t *root) override {
        json_t *settings = json_object_get(root, "settings");
        if (json_is_string(settings)) {
            const std::vector<uint8_t> bytes = string::fromBase64(json_string_value(settings));
            static_cast<void>(oc_engine_settings_load(engine, bytes.data(), bytes.size()));
        }
        json_t *patches = json_object_get(root, "patches");
        if (json_is_string(patches)) {
            const std::vector<uint8_t> bytes = string::fromBase64(json_string_value(patches));
            static_cast<void>(oc_engine_patches_load(engine, bytes.data(), bytes.size()));
        }
    }

    // The module's patches to and from a file, as the browser's simulator
    // downloads and loads them: the flash image that `oc-sim --patches`
    // keeps and `cargo xtask patches export` reads (journal/D-015,
    // R-new-patch-files). The context menu runs on the UI thread, beside
    // process(): the ABI takes the engine's lock (R4).
    void savePatchesFile() {
        std::vector<uint8_t> image(oc_engine_patches_image_len());
        if (oc_engine_patches_image(engine, image.data(), image.size()) != image.size()) {
            return;
        }
        std::string path = chooseFile(OSDIALOG_SAVE, "alambic-patches.bin");
        if (path.empty()) {
            return;
        }
        // As Rack's own save dialogs: a name typed without an extension
        // would be hidden from the load dialog's filter.
        if (system::getExtension(path).empty()) {
            path += ".bin";
        }
        try {
            system::writeFile(path, image);
        } catch (Exception &error) {
            warn("Could not write the patches: " + std::string(error.what()));
        }
    }

    // Replaces every patch by a file's, then loads the last one loaded or
    // saved, as the module does at power-up. Rack's undo puts the patches
    // back, through dataFromJson, and loads their last one; with none, every
    // slot is emptied.
    void loadPatchesFile() {
        const std::string path = chooseFile(OSDIALOG_OPEN, nullptr);
        if (path.empty()) {
            return;
        }
        const uint64_t size = system::getFileSize(path);
        if (size != oc_engine_patches_image_len()) {
            warn("That file is not a patches image: " + std::to_string(size) +
                 " bytes, where an image of Alambic's patches has " +
                 std::to_string(oc_engine_patches_image_len()) + ".");
            return;
        }
        std::vector<uint8_t> image;
        try {
            image = system::readFile(path);
        } catch (Exception &error) {
            warn("Could not read the patches: " + std::string(error.what()));
            return;
        }
        auto *change = new history::ModuleChange;
        change->name = "load Alambic patches";
        change->moduleId = id;
        change->oldModuleJ = APP->engine->moduleToJson(this);
        const int32_t verdict = oc_engine_patches_image_load(engine, image.data(), image.size());
        if (verdict == 2 || verdict == -1) {
            // Nothing changed: no step to undo.
            delete change;
            warn(verdict == 2 ? "The patches in that file could not be read: the module keeps its own."
                              : "That file is not a patches image.");
            return;
        }
        // From here the patches may have changed, a failure (-2) included:
        // the step is undoable whatever happened.
        change->newModuleJ = APP->engine->moduleToJson(this);
        APP->history->push(change);
        if (verdict == -2) {
            warn("The module failed while loading the patches: they may be lost. Undo puts them back.");
        } else if (verdict == 3) {
            warn("The last patch in that file is another version's: it stays in its slot as ????, "
                 "and the module keeps what it plays.");
        }
    }

    // The file dialog, its filter on the extension the browser's simulator
    // gives its downloads; empty when cancelled.
    static std::string chooseFile(osdialog_file_action action, const char *name) {
        osdialog_filters *filters = osdialog_filters_parse("Alambic patches (.bin):bin");
        char *chosen = osdialog_file(action, nullptr, name, filters);
        osdialog_filters_free(filters);
        if (chosen == nullptr) {
            return {};
        }
        std::string path = chosen;
        std::free(chosen);
        return path;
    }

    static void warn(const std::string &text) {
        osdialog_message(OSDIALOG_WARNING, OSDIALOG_OK, text.c_str());
    }

    // Converts a knob's movement since the last call into whole detents,
    // carrying the fractional remainder forward so it is never lost.
    int8_t encoderDelta(int index, float value) {
        const float moved = value - encoderPrev[index];
        encoderPrev[index] = value;
        encoderRemainder[index] += moved * kDetentsPerUnit;

        const float whole = std::trunc(encoderRemainder[index]);
        encoderRemainder[index] -= whole;

        const float clamped = std::fmax(-127.f, std::fmin(127.f, whole));
        return static_cast<int8_t>(clamped);
    }

    void process(const ProcessArgs &args) override {
        if (!engine) {
            return;
        }

        for (int channel = 0; channel < kCvChannels; ++channel) {
            Input &input = inputs[CV1_INPUT + channel];
            const int32_t millivolts = static_cast<int32_t>(std::lround(input.getVoltage() * 1000.f));
            // No cable state: the module cannot detect cables, so Rack must
            // not report one either (journal/D-019).
            oc_engine_set_cv_in(engine, static_cast<uint8_t>(channel), millivolts);
        }

        for (int channel = 0; channel < kTriggerChannels; ++channel) {
            const bool high = inputs[TR1_INPUT + channel].getVoltage() >= kTriggerHighVolts;
            oc_engine_set_trigger(engine, static_cast<uint8_t>(channel), high);
        }

        if (!encoderPrimed) {
            for (int index = 0; index < kEncoders; ++index) {
                encoderPrev[index] = params[LEFT_ENCODER_PARAM + index].getValue();
                encoderRemainder[index] = 0.f;
            }
            encoderPrimed = true;
        }
        const bool encoderChord = encoderChordTicks.load(std::memory_order_relaxed) > 0;
        oc_engine_encoder(engine, 0, encoderDelta(0, params[LEFT_ENCODER_PARAM].getValue()),
                           params[LEFT_BUTTON_PARAM].getValue() > 0.5f || encoderChord);
        oc_engine_encoder(engine, 1, encoderDelta(1, params[RIGHT_ENCODER_PARAM].getValue()),
                           params[RIGHT_BUTTON_PARAM].getValue() > 0.5f || encoderChord);
        // A pending chord holds both buttons down on top of whatever the panel
        // says, which is exactly what two thumbs would do on the hardware. It
        // is counted down in the tick loop below, not here: process() runs at
        // the host's sample rate, tens of times faster than the engine's 1 kHz,
        // so counting here would expire the hold before a single tick saw it.
        const bool chord = chordTicks.load(std::memory_order_relaxed) > 0;
        oc_engine_button(engine, 2, params[UP_PARAM].getValue() > 0.5f || chord);
        oc_engine_button(engine, 3, params[DOWN_PARAM].getValue() > 0.5f || chord);

        microsAccumulator += static_cast<double>(args.sampleTime) * 1e6;
        while (microsAccumulator >= kTickIntervalMicros) {
            microsAccumulator -= kTickIntervalMicros;
            totalMicros += static_cast<uint64_t>(kTickIntervalMicros);
            oc_engine_tick(engine, totalMicros);
            // A request made in between restarts the count; losing one of
            // its ten ticks to this decrement is harmless.
            if (chordTicks.load(std::memory_order_relaxed) > 0) {
                chordTicks.fetch_sub(1, std::memory_order_relaxed);
            }
            if (encoderChordTicks.load(std::memory_order_relaxed) > 0) {
                encoderChordTicks.fetch_sub(1, std::memory_order_relaxed);
            }
        }

        // One sample per process(), at Rack's own rate, from what the last
        // tick asked of each output: a tone plays at audio rate, a held
        // level reads back as the tick wrote it (journal/D-033).
        oc_engine_audio(engine, static_cast<uint32_t>(std::lround(args.sampleRate)));

        for (int channel = 0; channel < kCvChannels; ++channel) {
            const int32_t millivolts = oc_engine_cv_out(engine, static_cast<uint8_t>(channel));
            outputs[A_OUTPUT + channel].setVoltage(static_cast<float>(millivolts) / 1000.f);
        }
    }
};

// Renders the module's 128x64 monochrome screen by reading the framebuffer
// exposed through the ABI; it decides nothing about what is on it.
struct AlambicScreen : TransparentWidget {
    Alambic *module = nullptr;
    void draw(const DrawArgs &args) override {
        // One framebuffer pixel, so that 128 x 64 of them fill the box: the
        // widget gives it the framebuffer's 2:1 shape, and the smaller of
        // the two keeps any other shape from drawing past it.
        const float pixel = std::min(box.size.x / static_cast<float>(kScreenWidth),
                                     box.size.y / static_cast<float>(kScreenHeight));
        nvgBeginPath(args.vg);
        nvgRect(args.vg, 0.f, 0.f, box.size.x, box.size.y);
        nvgFillColor(args.vg, nvgRGB(0x10, 0x10, 0x10));
        nvgFill(args.vg);

        if (!module || !module->engine) {
            return;
        }
        // A copy, not a pointer into the engine: the audio thread may be
        // ticking it right now (journal/D-015, R4).
        std::array<uint8_t, kFrameBytes> frame;
        if (oc_engine_framebuffer_copy(module->engine, frame.data(), frame.size()) != frame.size()) {
            return;
        }

        nvgFillColor(args.vg, nvgRGB(0xe0, 0xe0, 0xe0));
        for (int y = 0; y < kScreenHeight; ++y) {
            const int page = y / 8;
            const uint8_t mask = static_cast<uint8_t>(1u << (y % 8));
            for (int x = 0; x < kScreenWidth; ++x) {
                const uint8_t byte = frame[page * kScreenWidth + x];
                if ((byte & mask) == 0) {
                    continue;
                }
                nvgBeginPath(args.vg);
                nvgRect(args.vg, static_cast<float>(x) * pixel, static_cast<float>(y) * pixel, pixel,
                        pixel);
                nvgFill(args.vg);
            }
        }
    }
};

struct AlambicWidget : ModuleWidget {
    explicit AlambicWidget(Alambic *module) {
        setModule(module);
        setPanel(createPanel(asset::plugin(pluginInstance, "res/Alambic.svg")));

        addChild(createWidget<ScrewBlack>(Vec(RACK_GRID_WIDTH, 0)));
        addChild(createWidget<ScrewBlack>(Vec(box.size.x - 2 * RACK_GRID_WIDTH, 0)));
        addChild(createWidget<ScrewBlack>(Vec(RACK_GRID_WIDTH, RACK_GRID_HEIGHT - RACK_GRID_WIDTH)));
        addChild(createWidget<ScrewBlack>(Vec(box.size.x - 2 * RACK_GRID_WIDTH, RACK_GRID_HEIGHT - RACK_GRID_WIDTH)));

        // The module's face (a uO_C T4.0 build), measured on it: the
        // screen, UP and DOWN over the two encoders, then the jacks four
        // abreast, TRIG IN, CV IN and OUT. 10 HP rather than its 8, so that
        // the screen keeps the 46 x 23 mm it is read at in Rack.
        // res-src/Alambic.svg draws the art around these same millimetres.
        constexpr float kCentre = 25.4f;
        constexpr float kLeftColumn = kCentre - 12.f;
        constexpr float kRightColumn = kCentre + 12.f;

        // UP/DOWN sit just under the screen, one per column.
        addParam(createParamCentered<TL1105>(mm2px(Vec(kLeftColumn, 46.8f)), module, Alambic::UP_PARAM));
        addParam(createParamCentered<TL1105>(mm2px(Vec(kRightColumn, 46.8f)), module, Alambic::DOWN_PARAM));

        // The two rotary encoders themselves.
        addParam(createParamCentered<RoundLargeBlackKnob>(mm2px(Vec(kLeftColumn, 62.8f)), module,
                                                            Alambic::LEFT_ENCODER_PARAM));
        addParam(createParamCentered<RoundLargeBlackKnob>(mm2px(Vec(kRightColumn, 62.8f)), module,
                                                            Alambic::RIGHT_ENCODER_PARAM));

        // Each encoder's push-to-click, directly beneath its knob so the
        // pairing reads visually even though Rack models them as two
        // separate widgets (a knob can't both drag and click in this API).
        addParam(createParamCentered<TL1105>(mm2px(Vec(kLeftColumn, 75.4f)), module, Alambic::LEFT_BUTTON_PARAM));
        addParam(
            createParamCentered<TL1105>(mm2px(Vec(kRightColumn, 75.4f)), module, Alambic::RIGHT_BUTTON_PARAM));

        // 3x4 I/O block: TRIG IN, then CV IN, then OUT, matching the
        // silkscreen order on the panel (and on the real hardware) instead
        // of grouping by channel.
        constexpr float kColumnX[kCvChannels] = {kCentre - 16.8f, kCentre - 5.6f, kCentre + 5.6f,
                                                 kCentre + 16.8f};
        constexpr float kTrigRowY = 88.f;
        constexpr float kCvRowY = 101.2f;
        constexpr float kOutRowY = 113.8f;
        for (int channel = 0; channel < kCvChannels; ++channel) {
            addInput(createInputCentered<PJ301MPort>(mm2px(Vec(kColumnX[channel], kTrigRowY)), module,
                                                       Alambic::TR1_INPUT + channel));
            addInput(createInputCentered<PJ301MPort>(mm2px(Vec(kColumnX[channel], kCvRowY)), module,
                                                       Alambic::CV1_INPUT + channel));
            addOutput(createOutputCentered<PJ301MPort>(mm2px(Vec(kColumnX[channel], kOutRowY)), module,
                                                         Alambic::A_OUTPUT + channel));
        }

        // Screen: 46 x 23 mm, the framebuffer's shape, centred inside the
        // bezel the panel draws around it.
        auto *screen = createWidget<AlambicScreen>(mm2px(Vec(kCentre - 23.f, 9.f)));
        screen->module = module;
        screen->box.size = mm2px(Vec(46.f, 23.f));
        addChild(screen);
    }

    // The app menu opens on UP and DOWN held together, which a single mouse
    // pointer cannot do on two momentary buttons. This entry performs the
    // gesture for the user; it toggles, exactly as the hardware chord does.
    void appendContextMenu(Menu *menu) override {
        auto *alambic = dynamic_cast<Alambic *>(module);
        if (alambic == nullptr) {
            return;
        }
        menu->addChild(new MenuSeparator);
        menu->addChild(createMenuItem("Open app menu", "up + down",
                                       [alambic]() { alambic->requestAppMenu(); }));
        menu->addChild(createMenuItem("Open the page SETUP names", "both encoders",
                                       [alambic]() { alambic->requestEncoderChord(); }));
        menu->addChild(new MenuSeparator);
        menu->addChild(createMenuItem("Load patches…", "",
                                       [alambic]() { alambic->loadPatchesFile(); }));
        menu->addChild(createMenuItem("Save patches…", "",
                                       [alambic]() { alambic->savePatchesFile(); }));
    }
};

Model *modelAlambic = createModel<Alambic, AlambicWidget>("Alambic");
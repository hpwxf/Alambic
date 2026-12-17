//! The applets' share of the code over `llvm-nm` text (`xtask::applet_size`),
//! with no firmware build: synthetic symbol tables in the tool's layout.

use xtask::applet_size::{Share, TypeSize, attribute, format_breakdown, parse_nm, states};

const NM: &str = "\
00001000 00000400 t <oc_core::apps::melody::MelodyApp as oc_core::apps::App>::render
00001400 00000100 t oc_core::apps::melody::sequence::Sequence::step
00001500 00000080 t <oc_core::apps::melody::sequence::Steps as serde_core::de::Deserialize>::deserialize::<&mut postcard::de::deserializer::Deserializer<postcard::de::flavors::Slice>>
00001580 00000200 t <oc_core::apps::supersaw::SupersawApp as oc_core::apps::App>::update
00001780 00000300 T oc_dsp::supersaw::oscillator::Bank::prepare
00001a80 00000040 t oc_dsp::phase_step
00001ac0 00000500 t <oc_core::apps::AppHost>::update
00001fc0 00000090 t oc_core::apps::param::ParamSpec::check
000020c0 00000050 t <oc_core::apps::sound::Sound as oc_core::audio::Generator>::apply
00002110 00000600 t oc_firmware::run
00002710 00000200 t oc_protocol::server::Server::receive
00002910 00000300 T DMA0_DMA16
00002c10 00000020 T __aeabi_memcpy
20000000 00000040 d some_static
00002c30 00000010 t <oc_core::apps::gfx_demo::GfxDemoApp as oc_core::apps::App>::name
00002c40 00000030 t oc_core::apps::common::shape::draw
00002c70 00000008 t <oc_core::apps::acidity::AcidityApp as oc_core::apps::App>::id
00002c80 00000060 t oc_core::apps::snapshot::capture
";

#[test]
fn functions_are_read_and_data_left_out() {
    let symbols = parse_nm(NM);
    assert_eq!(symbols.len(), 17, "the static is not code");
    assert_eq!(symbols[0].size, 400);
    assert!(symbols[2].name.contains("Deserialize>::deserialize"));
}

#[test]
fn each_applet_takes_its_module_and_its_dsp() {
    let breakdown = attribute(&parse_nm(NM));
    let share = |name: &str| breakdown.applets.get(name).copied().unwrap_or_default();
    assert_eq!(
        share("melody"),
        Share {
            bytes: 400 + 100 + 80,
            functions: 3
        },
        "its methods, its own modules, a generic over its type"
    );
    assert_eq!(
        share("supersaw").bytes,
        200 + 300,
        "its app and oc_dsp::supersaw"
    );
    assert_eq!(share("gfx_demo").bytes, 10);
    assert!(!breakdown.applets.contains_key("param"), "no applet");
    assert!(!breakdown.applets.contains_key("sound"));
    assert!(
        !breakdown.applets.contains_key("common"),
        "what applets share"
    );
    assert!(
        !breakdown.applets.contains_key("snapshot"),
        "no type of it implements App"
    );
}

#[test]
fn the_rest_is_shared_by_where_it_comes_from() {
    let breakdown = attribute(&parse_nm(NM));
    let shared = |name: &str| breakdown.shared.get(name).map_or(0, |share| share.bytes);
    assert_eq!(shared("oc_core, shared"), 500 + 90 + 50 + 30 + 60);
    assert_eq!(shared("oc_dsp, shared"), 40, "phase_step is no applet's");
    assert_eq!(shared("firmware, board, drivers"), 600);
    assert_eq!(shared("probe protocol"), 200);
    assert_eq!(shared("Rust core, USB, interrupts, the rest"), 300 + 20);
    let total: u64 = parse_nm(NM).iter().map(|symbol| symbol.size).sum();
    assert_eq!(breakdown.total(), total, "every function counted once");
}

#[test]
fn the_table_lists_the_applets_largest_first() {
    let text = format_breakdown(&attribute(&parse_nm(NM)));
    let melody = text.find("MELODY").unwrap();
    let supersaw = text.find("SUPERSAW").unwrap();
    let gfx = text.find("GFX DEMO").unwrap();
    assert!(melody < supersaw && supersaw < gfx, "{text}");
    assert!(text.contains("(firmware, board, drivers)"));
    assert!(text.contains("  ACIDITY "), "its module's name: {text}");
}

fn ty(path: &[&str], name: &str, size: u64) -> TypeSize {
    TypeSize {
        path: path.iter().map(|part| (*part).to_owned()).collect(),
        name: name.to_owned(),
        size,
    }
}

#[test]
fn a_state_is_the_app_type_of_an_applet_module() {
    let types = [
        ty(&["oc_core", "apps", "acidity"], "AcidityApp", 768),
        ty(&["oc_core", "apps", "acidity"], "Setting", 1),
        ty(&["oc_core", "apps", "acidity", "trace"], "Trace", 400),
        ty(&["oc_core", "apps", "melody"], "MelodyApp", 500),
        ty(&["oc_core", "apps", "common", "shape"], "ShapeApp", 9),
        ty(&["oc_core", "apps", "sound"], "SoundApp", 9),
        ty(&["oc_core", "apps"], "Instance", 772),
        ty(&["oc_core", "apps", "Instance"], "Acidity", 772),
        ty(&["oc_core", "modulation"], "AssignApp", 9),
    ];
    let (found, instance) = states(&types, &attribute(&parse_nm(NM)).applets);
    let found: Vec<_> = found.into_iter().collect();
    assert_eq!(
        found,
        [("acidity".to_owned(), 768), ("melody".to_owned(), 500)],
        "applet modules only, their App type only"
    );
    assert_eq!(instance, Some(772));
}

#[test]
fn the_table_marks_the_largest_state_and_gives_the_enum() {
    let mut breakdown = attribute(&parse_nm(NM));
    let (found, instance) = states(
        &[
            ty(&["oc_core", "apps", "melody"], "MelodyApp", 500),
            ty(&["oc_core", "apps", "supersaw"], "SupersawApp", 252),
            ty(&["oc_core", "apps"], "Instance", 504),
        ],
        &breakdown.applets,
    );
    breakdown.states = found;
    breakdown.instance = instance;
    let text = format_breakdown(&breakdown);
    let melody = text.lines().find(|line| line.contains("MELODY")).unwrap();
    assert!(melody.ends_with("state   500 B  largest"), "{melody}");
    let supersaw = text.lines().find(|line| line.contains("SUPERSAW")).unwrap();
    assert!(supersaw.ends_with("state   252 B"), "{supersaw}");
    assert!(
        text.ends_with("Instance (any applet, its tag included): 504 B"),
        "{text}"
    );
}

#[test]
fn without_debug_information_the_states_are_unknown() {
    let text = format_breakdown(&attribute(&parse_nm(NM)));
    assert!(
        text.lines().skip(1).all(|line| !line.contains(" state ")),
        "{text}"
    );
    assert!(text.ends_with("states unknown: the image has no debug information"));
}

/// An applet, a screensaver drawn in `oc_core` and partly in `oc_dsp`, and
/// what they both use.
const SAVER_NM: &str = "\
00001000 00000400 t <oc_core::apps::melody::MelodyApp as oc_core::apps::App>::render
00001400 00001000 t oc_core::screensaver::draw_band
00002400 00000100 t <oc_core::screensaver::fire::Field>::stamp
00002500 00000040 t oc_dsp::screensaver::fixed::unit
00002540 00000080 t <oc_core::engine::Engine>::render_screen
";

#[test]
fn a_screensaver_is_counted_apart_from_the_shared_code() {
    let breakdown = attribute(&parse_nm(SAVER_NM));
    assert_eq!(
        breakdown.screensavers.get("screensaver").copied(),
        Some(Share {
            bytes: 1000 + 100 + 40,
            functions: 3
        }),
        "its module in oc_core and in oc_dsp"
    );
    assert!(!breakdown.applets.contains_key("screensaver"));
    assert_eq!(
        breakdown
            .shared
            .get("oc_core, shared")
            .map(|share| share.bytes),
        Some(80),
        "the engine that starts it stays shared"
    );
    let total: u64 = parse_nm(SAVER_NM).iter().map(|symbol| symbol.size).sum();
    assert_eq!(breakdown.total(), total, "every function counted once");
}

#[test]
fn the_table_ranks_a_screensaver_among_the_applets() {
    let text = format_breakdown(&attribute(&parse_nm(SAVER_NM)));
    let saver = text
        .lines()
        .position(|line| line.starts_with("  SCREENSAVER "))
        .unwrap();
    let melody = text
        .lines()
        .position(|line| line.starts_with("  MELODY "))
        .unwrap();
    assert!(saver < melody, "the larger first: {text}");
    let line = text.lines().nth(saver).unwrap();
    assert!(line.ends_with("screensaver"), "marked as one: {line}");
    assert!(
        text.lines().next().unwrap().contains("screensaver"),
        "{text}"
    );
}

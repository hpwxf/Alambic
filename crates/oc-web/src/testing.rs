//! The module at the other end of the page, for the tests.

use oc_core::apps::AppId;
use oc_core::testing::{MockEngine, mock_engine};
use oc_protocol::server::{Identity, Server};
use oc_protocol::{Request, VERSION};

use crate::{Message, ProbeReader, frame};

/// A module end: the server over a mock engine, and the page's reader.
pub(crate) struct Module {
    server: Server,
    /// The engine it serves.
    pub(crate) engine: MockEngine,
    reader: ProbeReader,
}

impl Module {
    /// A module on its first applet, the session open.
    pub(crate) fn new() -> Self {
        let mut module = Self {
            server: Server::new(Identity {
                firmware: "0.6.0",
                build: "abc1234",
                can_reboot: false,
                can_store: false,
            }),
            engine: mock_engine(0),
            reader: ProbeReader::new(),
        };
        module.send(&frame(&Request::Hello { protocol: VERSION }));
        module
    }

    /// A module running `app`: an applet is set only while it runs
    /// (journal/D-046).
    pub(crate) fn running(app: AppId) -> Self {
        let mut module = Self::new();
        module.engine.select_app(app);
        module
    }

    /// What the page receives for `bytes`.
    pub(crate) fn send(&mut self, bytes: &[u8]) -> Vec<Message> {
        self.server.receive(bytes, &mut self.engine);
        let queue = self.server.outgoing();
        let waiting = queue.peek(usize::MAX).to_vec();
        queue.consume(waiting.len());
        self.reader.push(&waiting)
    }

    /// What the page receives over one tick of a millisecond, `CV2` at
    /// `millivolts`: a sample when a stream asks for one.
    pub(crate) fn tick(&mut self, millivolts: i32) -> Vec<Message> {
        use oc_core::platform::CvChannel;

        self.engine.parts_mut().0.patch(CvChannel::Two, millivolts);
        self.engine.clock().advance(1_000);
        let report = self.engine.tick();
        self.server.after_tick(&report, &mut self.engine);
        let queue = self.server.outgoing();
        let waiting = queue.peek(usize::MAX).to_vec();
        queue.consume(waiting.len());
        self.reader.push(&waiting)
    }
}

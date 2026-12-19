#[cfg(not(any(feature = "miyoo", feature = "simulator")))]
mod mock;

#[cfg(feature = "miyoo")]
pub mod miyoo;
#[cfg(feature = "simulator")]
pub mod simulator;

use anyhow::Result;
use async_trait::async_trait;
use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};

use crate::{
    battery::Battery,
    display::{Display, settings::DisplaySettings},
};

#[cfg(feature = "miyoo")]
pub type DefaultPlatform = miyoo::MiyooPlatform;

#[cfg(feature = "simulator")]
pub type DefaultPlatform = simulator::SimulatorPlatform;

#[cfg(not(any(feature = "miyoo", feature = "simulator")))]
pub type DefaultPlatform = mock::MockPlatform;

// Platform is not threadsafe because it is ?Send
#[async_trait(?Send)]
pub trait Platform {
    type Display: Display;
    type Battery: Battery + 'static;
    type SuspendContext;

    fn new() -> Result<Self>
    where
        Self: Sized;

    fn display(&mut self) -> Result<Self::Display>;

    /// A display whose pixmap may start empty, for callers that fill only the part of the
    /// frame they need with `Display::read_rect`
    fn display_partial(&mut self) -> Result<Self::Display> {
        self.display()
    }

    fn battery(&self) -> Result<Self::Battery>;

    async fn poll(&mut self) -> KeyEvent;

    /// Reads the keys held right now; empty on platforms that cannot tell
    fn held_keys(&self) -> EnumMap<Key, bool> {
        EnumMap::default()
    }

    fn shutdown(&self) -> Result<()>;

    fn boot_source(&self) -> BootSource {
        BootSource::Unknown
    }

    fn suspend(&self) -> Result<Self::SuspendContext>;

    fn unsuspend(&self, ctx: Self::SuspendContext) -> Result<()>;

    fn set_volume(&mut self, volume: i32) -> Result<()>;

    fn get_brightness(&self) -> Result<u8>;

    fn set_brightness(&mut self, brightness: u8) -> Result<()>;

    fn set_display_settings(&mut self, settings: &mut DisplaySettings) -> Result<()>;

    fn device_model() -> String;

    fn firmware() -> String;

    fn has_wifi() -> bool;

    fn has_lid() -> bool;

    /// Checks for an indicator LED that software can drive.
    fn has_led() -> bool;

    /// Lights or darkens the indicator LED; does nothing on a device without one.
    fn set_led(lit: bool) -> Result<()>;

    fn daemon(&self) {}
}

/// What switched the device on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootSource {
    Charger,
    PowerButton,
    /// The platform cannot tell.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEvent {
    Pressed(Key),
    Released(Key),
    Autorepeat(Key),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    X,
    Y,
    Start,
    Select,
    L,
    R,
    Menu,
    L2,
    R2,
    Power,
    VolDown,
    VolUp,
    LidClose,
    Unknown,
}

//! Register access to the AXP22x power management chip, over the I2C character device.

use std::fs::OpenOptions;
use std::os::fd::AsRawFd;

use anyhow::{Context, Result};

const I2C_BUS: &str = "/dev/i2c-1";
const AXP_ADDRESS: u16 = 0x34;

const I2C_RDWR: usize = 0x0707;
const I2C_M_RD: u16 = 0x0001;

const REG_POWER_INPUT_STATUS: u8 = 0x00;
/// Set when the charger input switched the chip on.
const BOOT_SOURCE_IS_CHARGER: u8 = 1 << 0;

#[repr(C)]
struct I2cMsg {
    addr: u16,
    flags: u16,
    len: u16,
    buf: *mut u8,
}

#[repr(C)]
struct I2cRdwrIoctlData {
    msgs: *mut I2cMsg,
    nmsgs: u32,
}

nix::ioctl_write_ptr_bad!(i2c_rdwr, I2C_RDWR, I2cRdwrIoctlData);

fn read_register(reg: u8) -> Result<u8> {
    let bus = OpenOptions::new()
        .read(true)
        .write(true)
        .open(I2C_BUS)
        .with_context(|| format!("failed to open {I2C_BUS}"))?;

    let mut reg = reg;
    let mut value = 0u8;
    let mut msgs = [
        I2cMsg {
            addr: AXP_ADDRESS,
            flags: 0,
            len: 1,
            buf: &mut reg,
        },
        I2cMsg {
            addr: AXP_ADDRESS,
            flags: I2C_M_RD,
            len: 1,
            buf: &mut value,
        },
    ];
    let data = I2cRdwrIoctlData {
        msgs: msgs.as_mut_ptr(),
        nmsgs: msgs.len() as u32,
    };
    // SAFETY: `data` points at `msgs`, whose buffers outlive the call and match their `len`.
    unsafe { i2c_rdwr(bus.as_raw_fd(), &data) }.context("failed to read AXP register")?;
    Ok(value)
}

/// Checks whether plugging in a charger switched the device on; returns false for the power key.
pub fn powered_on_by_charger() -> Result<bool> {
    Ok(read_register(REG_POWER_INPUT_STATUS)? & BOOT_SOURCE_IS_CHARGER != 0)
}

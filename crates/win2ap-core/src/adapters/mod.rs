//! Product adapters. Kits stay in iopp; vendor implementations live here.

pub mod alac;
pub mod cidermill;
pub mod cidermill_rtp;
pub mod cidermill_inbound;
pub mod cidermill_outbound;
pub mod mdns;
pub mod ntp;
pub mod rtp;
pub mod wasapi;

#[cfg(feature = "atv-mrp-route")]
pub mod pyatv_mrp;

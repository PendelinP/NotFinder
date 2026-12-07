//! nf-mtp against a virtual phone (mtp-rs `virtual-device`): the full MTP
//! protocol runs in-process against temporary folders, so no hardware is
//! needed.

mod browse;
mod changes;
mod session;
mod support;
mod transfers;

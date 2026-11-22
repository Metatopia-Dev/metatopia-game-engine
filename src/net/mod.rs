//! Multiplayer Networking Subsystem
//!
//! Provides a complete, low-latency UDP multiplayer networking stack:
//! - Binary packet serialization (`ClientMessage`, `ServerMessage`)
//! - Non-blocking UDP transport with sequencing and reliability channels
//! - Authoritative game server (`NetServer`) managing client sessions & snapshot broadcasts
//! - Multiplayer client (`NetClient`) with input queuing and RTT tracking
//! - Entity replication, snapshot interpolation, and client-side prediction

pub mod client;
pub mod protocol;
pub mod replication;
pub mod server;
pub mod transport;

pub use client::{ConnectionState, NetClient};
pub use protocol::{
    ChannelType, ClientMessage, EntityState, PROTOCOL_MAGIC, PROTOCOL_VERSION, ServerMessage,
};
pub use replication::{ClientPrediction, SavedInput, Snapshot, SnapshotBuffer};
pub use server::{ClientSession, CrossPortalHitResult, NetServer};
pub use transport::{Packet, PacketHeader, UdpTransport};

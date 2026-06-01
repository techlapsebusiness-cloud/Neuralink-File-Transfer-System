//! QUIC server and client using quinn + rustls.

pub mod client;
pub mod handshake;
pub mod server;
pub mod stream;

pub use client::QuicClient;
pub use handshake::{
    build_hello, client_handshake, client_pair, server_accept_stream, server_handshake,
    server_pair, wait_transfer_accept, IncomingStream,
};
pub use server::QuicServer;
pub use stream::{
    accept_data_stream, open_data_stream, read_binary_chunk, read_binary_chunk_from_stream,
    send_control_frame, write_binary_chunk, ControlStream, SharedControlSend,
};

//! TLS certificate verification by pinned BLAKE3 fingerprint.

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, Error as RustlsError, SignatureScheme};
use std::collections::HashSet;
pub fn fingerprint_of_cert(cert: &CertificateDer<'_>) -> String {
    let hash = blake3::hash(cert.as_ref());
    hex::encode(hash.as_bytes())
}

/// Trust server certs whose fingerprint is in `trusted` or own cert; optionally allow unknown (pairing).
#[derive(Debug)]
pub struct FingerprintVerifier {
    trusted: HashSet<String>,
    allow_unknown: bool,
}

impl FingerprintVerifier {
    pub fn new(
        trusted_fingerprints: impl IntoIterator<Item = String>,
        allow_unknown: bool,
    ) -> Self {
        Self { trusted: trusted_fingerprints.into_iter().collect(), allow_unknown }
    }

    fn verify_cert(&self, cert: &CertificateDer<'_>) -> Result<ServerCertVerified, RustlsError> {
        let fp = fingerprint_of_cert(cert);
        if self.trusted.contains(&fp) || self.allow_unknown {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(RustlsError::General(format!("untrusted peer certificate fingerprint {fp}")))
        }
    }
}

impl ServerCertVerifier for FingerprintVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, RustlsError> {
        self.verify_cert(end_entity)
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![
            SignatureScheme::ECDSA_NISTP256_SHA256,
            SignatureScheme::ECDSA_NISTP384_SHA384,
            SignatureScheme::ED25519,
            SignatureScheme::RSA_PSS_SHA256,
        ]
    }
}

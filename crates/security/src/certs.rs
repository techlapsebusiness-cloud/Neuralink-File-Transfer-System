use crate::verifier::FingerprintVerifier;
use neuralink_shared::{NeuralinkError, Result};
use rcgen::{CertificateParams, KeyPair};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ClientConfig, ServerConfig};
use std::path::Path;
use std::sync::Arc;

pub const SNI_NAME: &str = "neuralink.local";

/// Local device TLS identity (certificate + private key DER).
pub struct Identity {
    pub cert_der: Vec<u8>,
    pub key_der: Vec<u8>,
    pub fingerprint: String,
}

impl Identity {
    pub fn load_or_generate(keys_dir: &Path, hostname: &str) -> Result<Self> {
        let cert_path = keys_dir.join("device.crt");
        let key_path = keys_dir.join("device.key");

        if cert_path.exists() && key_path.exists() {
            Self::load_from_files(&cert_path, &key_path)
        } else {
            std::fs::create_dir_all(keys_dir)
                .map_err(|e| NeuralinkError::Security(e.to_string()))?;
            let identity = Self::generate(hostname)?;
            identity.save(&cert_path, &key_path)?;
            Ok(identity)
        }
    }

    pub fn generate(hostname: &str) -> Result<Self> {
        let key_pair = KeyPair::generate().map_err(|e| NeuralinkError::Security(e.to_string()))?;
        let sans = vec![hostname.to_string(), SNI_NAME.to_string()];
        let mut params =
            CertificateParams::new(sans).map_err(|e| NeuralinkError::Security(e.to_string()))?;
        params.distinguished_name.push(
            rcgen::DnType::CommonName,
            rcgen::DnValue::Utf8String("NEURALINK Terminal".into()),
        );
        let cert =
            params.self_signed(&key_pair).map_err(|e| NeuralinkError::Security(e.to_string()))?;
        let cert_der = cert.der().to_vec();
        let key_der = key_pair.serialize_der();
        let fingerprint = cert_fingerprint(&cert_der);
        Ok(Self { cert_der, key_der, fingerprint })
    }

    fn load_from_files(cert_path: &Path, key_path: &Path) -> Result<Self> {
        let cert_der =
            std::fs::read(cert_path).map_err(|e| NeuralinkError::Security(e.to_string()))?;
        let key_der =
            std::fs::read(key_path).map_err(|e| NeuralinkError::Security(e.to_string()))?;
        let fingerprint = cert_fingerprint(&cert_der);
        Ok(Self { cert_der, key_der, fingerprint })
    }

    pub fn save(&self, cert_path: &Path, key_path: &Path) -> Result<()> {
        std::fs::write(cert_path, &self.cert_der)
            .map_err(|e| NeuralinkError::Security(e.to_string()))?;
        std::fs::write(key_path, &self.key_der)
            .map_err(|e| NeuralinkError::Security(e.to_string()))?;
        Ok(())
    }

    pub fn cert_der(&self) -> CertificateDer<'static> {
        CertificateDer::from(self.cert_der.clone())
    }

    pub fn key_der(&self) -> PrivateKeyDer<'static> {
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key_der.clone()))
    }
}

fn cert_fingerprint(der: &[u8]) -> String {
    let hash = blake3::hash(der);
    hex::encode(hash.as_bytes())
}

pub struct TlsConfig {
    pub server: Arc<ServerConfig>,
    pub fingerprint: String,
    identity: Identity,
}

impl TlsConfig {
    pub fn from_identity(identity: &Identity) -> Result<Self> {
        let cert = identity.cert_der();
        let key = identity.key_der();

        let server = ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(vec![cert], key.clone_key())
            .map_err(|e| NeuralinkError::Security(e.to_string()))?;

        Ok(Self {
            server: Arc::new(server),
            fingerprint: identity.fingerprint.clone(),
            identity: Identity {
                cert_der: identity.cert_der.clone(),
                key_der: identity.key_der.clone(),
                fingerprint: identity.fingerprint.clone(),
            },
        })
    }

    /// Build QUIC client TLS config trusting pinned peer fingerprints.
    pub fn build_client(
        &self,
        trusted_fingerprints: &[String],
        allow_unknown: bool,
    ) -> Result<Arc<ClientConfig>> {
        let mut trusted: Vec<String> = trusted_fingerprints.to_vec();
        trusted.push(self.fingerprint.clone());

        let verifier = Arc::new(FingerprintVerifier::new(trusted, allow_unknown));

        let client =
            ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_safe_default_protocol_versions()
                .map_err(|e| NeuralinkError::Security(e.to_string()))?
                .dangerous()
                .with_custom_certificate_verifier(verifier)
                .with_no_client_auth();

        Ok(Arc::new(client))
    }

    pub fn identity(&self) -> &Identity {
        &self.identity
    }
}

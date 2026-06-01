use chrono::{Duration, Utc};
use neuralink_shared::{DeviceId, PairingMethod, PairingRequest, TrustedDevice};
use parking_lot::RwLock;
use rand::Rng;
use std::collections::HashMap;

pub struct PairingSession {
    pub passphrase: String,
    pub request: PairingRequest,
}

pub struct PairingManager {
    pending: RwLock<HashMap<DeviceId, PairingSession>>,
    trusted: RwLock<Vec<TrustedDevice>>,
    /// Code typed on the receiver before the initiator connects (`pair accept CODE`).
    armed_code: RwLock<Option<String>>,
}

impl PairingManager {
    pub fn new() -> Self {
        Self {
            pending: RwLock::new(HashMap::new()),
            trusted: RwLock::new(Vec::new()),
            armed_code: RwLock::new(None),
        }
    }

    pub fn generate_passphrase(&self, requester_id: DeviceId, hostname: String) -> PairingSession {
        let mut rng = rand::thread_rng();
        let passphrase: String = (0..8)
            .map(|_| {
                const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
                let idx = rng.gen_range(0..CHARS.len());
                CHARS[idx] as char
            })
            .collect();

        let request = PairingRequest {
            requester_id: requester_id.clone(),
            requester_hostname: hostname,
            method: PairingMethod::Passphrase,
            passphrase_hint: Some(format!("{}-****", &passphrase[..4.min(passphrase.len())])),
            expires_at: Utc::now() + Duration::minutes(5),
        };

        let session = PairingSession { passphrase: passphrase.clone(), request };
        self.pending.write().insert(requester_id, session.clone());
        session
    }

    pub fn verify_passphrase(&self, requester_id: &DeviceId, code: &str) -> bool {
        let pending = self.pending.read();
        pending.get(requester_id).map(|s| s.passphrase.eq_ignore_ascii_case(code)).unwrap_or(false)
    }

    /// Arm the receiver with a passphrase shown by the initiator (`pair accept CODE`).
    pub fn arm_receiver_code(&self, code: String) {
        *self.armed_code.write() = Some(code);
    }

    /// Verify an incoming pairing request (initiator passphrase or armed receiver code).
    pub fn verify_incoming_pair(&self, requester_id: &DeviceId, code: &str) -> bool {
        if self.verify_passphrase(requester_id, code) {
            return true;
        }
        let mut armed = self.armed_code.write();
        if let Some(expected) = armed.as_ref() {
            if expected.eq_ignore_ascii_case(code) {
                armed.take();
                return true;
            }
        }
        false
    }

    pub fn complete_pairing(
        &self,
        device_id: DeviceId,
        hostname: String,
        nickname: Option<String>,
        fingerprint: String,
    ) -> TrustedDevice {
        self.pending.write().remove(&device_id);
        let device = TrustedDevice {
            device_id,
            hostname,
            nickname,
            public_key_fingerprint: fingerprint,
            paired_at: Utc::now(),
        };
        self.trusted.write().push(device.clone());
        device
    }

    pub fn is_trusted(&self, device_id: &DeviceId) -> bool {
        self.trusted.read().iter().any(|d| d.device_id == *device_id)
    }

    pub fn is_trusted_fingerprint(&self, fingerprint: &str) -> bool {
        self.trusted
            .read()
            .iter()
            .any(|d| d.public_key_fingerprint.eq_ignore_ascii_case(fingerprint))
    }

    pub fn trusted_fingerprints(&self) -> Vec<String> {
        self.trusted.read().iter().map(|d| d.public_key_fingerprint.clone()).collect()
    }

    pub fn trusted_devices(&self) -> Vec<TrustedDevice> {
        self.trusted.read().clone()
    }

    pub fn load_trusted(&self, devices: Vec<TrustedDevice>) {
        *self.trusted.write() = devices;
    }

    pub fn pending_requests(&self) -> Vec<PairingRequest> {
        self.pending.read().values().map(|s| s.request.clone()).collect()
    }
}

impl Default for PairingManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for PairingSession {
    fn clone(&self) -> Self {
        Self { passphrase: self.passphrase.clone(), request: self.request.clone() }
    }
}

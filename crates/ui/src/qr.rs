use qrcode::render::unicode;
use qrcode::QrCode;

/// Render a pairing passphrase as a terminal QR code block.
pub fn render_qr(passphrase: &str) -> String {
    let code = QrCode::new(passphrase.as_bytes()).expect("QR generation failed");
    code.render::<unicode::Dense1x2>()
        .dark_color(unicode::Dense1x2::Dark)
        .light_color(unicode::Dense1x2::Light)
        .build()
}

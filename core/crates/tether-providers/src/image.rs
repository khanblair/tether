//! Shared validation and encoding for provider image inputs.

use crate::{ChatRequestOptions, ImageData, ProviderError};

/// Anthropic's maximum image size.
pub(crate) const ANTHROPIC_LIMIT: usize = 5 * 1024 * 1024;
/// OpenAI's maximum image size.
pub(crate) const OPENAI_LIMIT: usize = 20 * 1024 * 1024;
/// Gemini's maximum inline image size.
pub(crate) const GEMINI_LIMIT: usize = 20 * 1024 * 1024;

/// Returns validated image data for one message part.
///
/// Unknown model image support is allowed. The provider may reject the request if the model
/// later proves not to accept images. A known `No` capability is rejected before encoding.
pub(crate) fn image<'a>(
    blob_hash: &str,
    media_type: &str,
    options: &'a ChatRequestOptions,
    limit_bytes: usize,
    model: &str,
) -> Result<&'a ImageData, ProviderError> {
    if options.supports_images == tether_types::Support::No {
        return Err(ProviderError::NotSupported {
            model: model.to_owned(),
            feature: "image input".to_owned(),
        });
    }
    let data = options
        .image_data
        .get(blob_hash)
        .ok_or_else(|| ProviderError::InvalidImage {
            blob_hash: blob_hash.to_owned(),
            message: "resolved bytes were not supplied".to_owned(),
        })?;
    if data.mime_type != media_type {
        return Err(ProviderError::InvalidImage {
            blob_hash: blob_hash.to_owned(),
            message: format!("media type is {}, expected {media_type}", data.mime_type),
        });
    }
    if !matches!(
        media_type,
        "image/jpeg" | "image/png" | "image/gif" | "image/webp"
    ) {
        return Err(ProviderError::InvalidImage {
            blob_hash: blob_hash.to_owned(),
            message: format!("unsupported media type {media_type}"),
        });
    }
    if data.bytes.len() > limit_bytes {
        return Err(ProviderError::ImageTooLarge {
            blob_hash: blob_hash.to_owned(),
            limit_bytes,
        });
    }
    Ok(data)
}

/// Encodes bytes as standard base64 without reading from the blob store.
pub(crate) fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0];
        encoded.push(ALPHABET[(first >> 2) as usize] as char);
        encoded.push(
            ALPHABET[((first & 0b11) << 4 | chunk.get(1).copied().unwrap_or(0) >> 4) as usize]
                as char,
        );
        if let Some(second) = chunk.get(1) {
            encoded.push(
                ALPHABET
                    [((second & 0b1111) << 2 | chunk.get(2).copied().unwrap_or(0) >> 6) as usize]
                    as char,
            );
        } else {
            encoded.push('=');
        }
        if let Some(third) = chunk.get(2) {
            encoded.push(ALPHABET[(third & 0b11_1111) as usize] as char);
        } else {
            encoded.push('=');
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use tether_types::Support;

    fn options(mime_type: &str, bytes: Vec<u8>) -> ChatRequestOptions {
        ChatRequestOptions {
            image_data: HashMap::from([(
                "hash".to_owned(),
                ImageData {
                    mime_type: mime_type.to_owned(),
                    bytes,
                },
            )]),
            supports_images: Support::Yes,
            ..ChatRequestOptions::default()
        }
    }

    #[test]
    fn unsupported_media_types_are_rejected() {
        let options = options("image/tiff", vec![1]);
        let result = image("hash", "image/tiff", &options, OPENAI_LIMIT, "gpt-4.1");
        assert!(matches!(result, Err(ProviderError::InvalidImage { .. })));
    }

    #[test]
    fn images_over_the_provider_limit_are_rejected() {
        let options = options("image/png", vec![1, 2, 3]);
        let result = image("hash", "image/png", &options, 2, "gpt-4.1");
        assert!(matches!(result, Err(ProviderError::ImageTooLarge { .. })));
    }

    #[test]
    fn each_provider_limit_accepts_the_exact_size_and_rejects_one_more() {
        for limit in [ANTHROPIC_LIMIT, OPENAI_LIMIT, GEMINI_LIMIT] {
            let exact = options("image/png", vec![0; limit]);
            assert!(image("hash", "image/png", &exact, limit, "unknown-model").is_ok());
            let over = options("image/png", vec![0; limit + 1]);
            assert!(matches!(
                image("hash", "image/png", &over, limit, "unknown-model"),
                Err(ProviderError::ImageTooLarge { limit_bytes, .. }) if limit_bytes == limit
            ));
        }
    }

    #[test]
    fn missing_bytes_and_mismatched_mime_are_rejected() {
        let missing = ChatRequestOptions {
            supports_images: Support::Unknown,
            ..ChatRequestOptions::default()
        };
        assert!(matches!(
            image(
                "missing",
                "image/png",
                &missing,
                OPENAI_LIMIT,
                "unknown-model"
            ),
            Err(ProviderError::InvalidImage { .. })
        ));

        let mismatched = options("image/jpeg", vec![1]);
        assert!(matches!(
            image(
                "hash",
                "image/png",
                &mismatched,
                OPENAI_LIMIT,
                "unknown-model"
            ),
            Err(ProviderError::InvalidImage { .. })
        ));
    }

    #[test]
    fn base64_padding_matches_known_vectors() {
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
    }
}

//! Construct raw extension fixtures independently of the production reader.
//! Deliberately performs no validation, so tests can also exercise invalid inputs.
pub fn append(
    pack: &[u8],
    manifest: &impl serde::Serialize,
    payload: &[u8],
) -> anyhow::Result<Vec<u8>> {
    let json = serde_json::to_vec(manifest)?;
    let mut result = pack.to_vec();
    result.extend_from_slice(b"RRHDGLB\0");
    result.extend_from_slice(&1u32.to_le_bytes());
    result.extend_from_slice(&(json.len() as u32).to_le_bytes());
    result.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    result.extend_from_slice(&json);
    result.extend_from_slice(payload);
    Ok(result)
}

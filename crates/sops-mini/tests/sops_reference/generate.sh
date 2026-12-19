#!/usr/bin/env bash
# crates/sops-mini/tests/sops_reference/generate.sh
#
# Regenerates the reference files from the clear inputs, using the real sops and the committed test keys.
#
#   clear/NN-name.yaml          inputs (committed, written by hand); clear/json-NN-name.json for JSON,
#                               clear/binary-NN-name.bin for binary files
#   encrypted/NN-name.enc.yaml  written by sops (json-NN-name.enc.json, binary-NN-name.enc)
#   decrypted/NN-name.yaml      `sops decrypt` of the encrypted file (expected clear output)
#   VERSIONS.txt                sops and age versions used, generation date
#
# Usage: SOPS_BIN=/path/to/sops AGE_KEYGEN=/path/to/age-keygen ./generate.sh
# Both default to the binaries found in PATH. Every run produces new ciphertexts (random data keys and IVs):
# commit the result only when the inputs or the sops version change.
#
# OpenBao / Vault Transit files are written through a fake Transit server (vault_mock.py, needs python3): the
# format of the metadata is real, the wrapping is not. Interoperability with a real Vault is tested
# dynamically (tests marked #[ignore]).

set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
keys="${here}/../keys"
sops="${SOPS_BIN:-sops}"
age_keygen="${AGE_KEYGEN:-age-keygen}"

# Post-quantum recipients need a sops built with age >= 1.3 (sops >= 3.12).
min_sops_major=3
min_sops_minor=12

command -v "${sops}" >/dev/null || { echo "sops not found (set SOPS_BIN)" >&2; exit 1; }
command -v "${age_keygen}" >/dev/null || { echo "age-keygen not found (set AGE_KEYGEN)" >&2; exit 1; }

sops_version="$("${sops}" --version --disable-version-check | awk 'NR == 1 { print $2 }')"
IFS=. read -r major minor _ <<<"${sops_version}"
if (( major < min_sops_major || (major == min_sops_major && minor < min_sops_minor) )); then
    echo "sops ${sops_version} is too old: ${min_sops_major}.${min_sops_minor} or later is needed" >&2
    exit 1
fi

recipient() { "${age_keygen}" -y "${keys}/$1.txt"; }
classic_1="$(recipient age-classic-1)"
classic_2="$(recipient age-classic-2)"
pq_1="$(recipient age-pq-1)"
pq_2="$(recipient age-pq-2)"

# sops reads one key file: give it every test identity, so every reference file can be decrypted.
all_keys="$(mktemp)"
trap 'rm -f "${all_keys}"' EXIT
cat "${keys}"/age-*.txt >"${all_keys}"
export SOPS_AGE_KEY_FILE="${all_keys}"
# Keep sops away from any user configuration (.sops.yaml, keyservice).
cd "${here}"

rm -rf encrypted decrypted
mkdir -p encrypted decrypted

# encrypt OUTPUT_NAME INPUT_NAME RECIPIENTS: encrypts clear/INPUT_NAME.yaml into encrypted/OUTPUT_NAME.enc.yaml.
encrypt() {
    "${sops}" encrypt --age "$3" "clear/$2.yaml" >"encrypted/$1.enc.yaml"
}

# One file per YAML input, single classic recipient.
for input in clear/*.yaml; do
    name="$(basename "${input}" .yaml)"
    encrypt "${name}" "${name}" "${classic_1}"
done

# Several recipients.
encrypt 11-two-recipients 01-flat "${classic_1},${classic_2}"

# A file edited twice by sops (same data key, new values, new MAC and lastmodified).
encrypt 12-edited-twice 02-nested "${classic_1}"
"${sops}" set encrypted/12-edited-twice.enc.yaml '["ldap"]["bind_password"]' '"first-edit"'
"${sops}" set encrypted/12-edited-twice.enc.yaml '["oidc"]["keycloak"]["client_secret"]' '"second-edit"'

# Post-quantum recipients.
encrypt 13-pq 02-nested "${pq_1}"
encrypt 14-two-pq 01-flat "${pq_1},${pq_2}"

# Mixed classic and post-quantum recipients (sops-mini refuses to write it by default; it must read it).
encrypt 15-mixed 01-flat "${classic_1},${pq_1}"

# Recipient added by sops with a new data key.
encrypt 16-rotated-add 01-flat "${classic_1}"
"${sops}" rotate --in-place --add-age "${classic_2}" encrypted/16-rotated-add.enc.yaml

# Encryption rules (clear/19-rules.yaml, also encrypted above with the default suffix).
encrypt_with() {
    "${sops}" encrypt --age "${classic_1}" "$2" "$3" clear/19-rules.yaml >"encrypted/$1.enc.yaml"
}
encrypt_with 20-encrypted-regex --encrypted-regex '^(password|token)$'
encrypt_with 21-unencrypted-regex --unencrypted-regex '^(host|port|url)$'
encrypt_with 22-encrypted-regex-subtree --encrypted-regex 'db'
# mac_only_encrypted has no command-line flag: it comes from a creation rule.
rules_config="$(mktemp --suffix .yaml)"
printf 'creation_rules:\n  - age: %s\n    encrypted_regex: ^(password|token)$\n    mac_only_encrypted: true\n' \
    "${classic_1}" >"${rules_config}"
"${sops}" --config "${rules_config}" encrypt clear/19-rules.yaml >encrypted/23-mac-only-encrypted.enc.yaml
rm -f "${rules_config}"

# OpenBao / Vault Transit, through the fake server (see vault_mock.py): files with `hc_vault` metadata as
# sops writes them. The Vault address is fixed because it is written into the files.
vault_port=8299
vault_token=reference-token
python3 vault_mock.py "${vault_port}" "${vault_token}" &
vault_pid=$!
trap 'rm -f "${all_keys}"; kill "${vault_pid}" 2>/dev/null || true' EXIT
sleep 1
vault_uri="http://127.0.0.1:${vault_port}/v1/transit/keys/sops"
VAULT_TOKEN="${vault_token}" "${sops}" encrypt --hc-vault-transit "${vault_uri}" clear/02-nested.yaml \
    >encrypted/17-vault.enc.yaml
VAULT_TOKEN="${vault_token}" "${sops}" encrypt --age "${classic_1}" --hc-vault-transit "${vault_uri}" \
    clear/01-flat.yaml >encrypted/18-age-and-vault.enc.yaml

# JSON: clear/json-*.json inputs, same keys and Vault server.
for name in json-01-types json-02-nested json-03-empty; do
    "${sops}" encrypt --age "${classic_1}" "clear/${name}.json" >"encrypted/${name}.enc.json"
done
"${sops}" encrypt --age "${pq_1}" clear/json-02-nested.json >encrypted/json-04-pq.enc.json
"${sops}" encrypt --age "${classic_1},${classic_2}" clear/json-01-types.json \
    >encrypted/json-05-two-recipients.enc.json
VAULT_TOKEN="${vault_token}" "${sops}" encrypt --age "${classic_1}" --hc-vault-transit "${vault_uri}" \
    clear/json-02-nested.json >encrypted/json-06-age-and-vault.enc.json
"${sops}" encrypt --age "${classic_1}" --encrypted-regex '^(bind_password|token)$' \
    clear/json-02-nested.json >encrypted/json-07-encrypted-regex.enc.json

# Binary: clear/binary-*.bin inputs (any bytes), written in the JSON envelope of sops.
"${sops}" encrypt --age "${classic_1}" clear/binary-01-bytes.bin >encrypted/binary-01-bytes.enc
"${sops}" encrypt --age "${classic_1}" clear/binary-02-empty.bin >encrypted/binary-02-empty.enc
"${sops}" encrypt --age "${pq_1}" clear/binary-01-bytes.bin >encrypted/binary-03-pq.enc

# Expected clear output: what sops itself decrypts.
for file in encrypted/*.enc.yaml; do
    name="$(basename "${file}" .enc.yaml)"
    VAULT_TOKEN="${vault_token}" "${sops}" decrypt "${file}" >"decrypted/${name}.yaml"
done
for file in encrypted/*.enc.json; do
    name="$(basename "${file}" .enc.json)"
    VAULT_TOKEN="${vault_token}" "${sops}" decrypt "${file}" >"decrypted/${name}.json"
done
for file in encrypted/binary-*.enc; do
    name="$(basename "${file}" .enc)"
    "${sops}" decrypt "${file}" >"decrypted/${name}.bin"
done

{
    echo "# crates/sops-mini/tests/sops_reference/VERSIONS.txt"
    echo "sops: ${sops_version}"
    echo "age-keygen: $("${age_keygen}" --version)"
    echo "generated: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
} >VERSIONS.txt

echo "reference files written with sops ${sops_version}"

#!/usr/bin/env bash
# ==============================================================
# Sui Private Chain — Genesis Üretme Scripti (Üretim)
#
# KULLANIM:
#   ./generate-genesis.sh \
#     --hostnames "v0.example.com,v1.example.com,v2.example.com,v3.example.com" \
#     --publish-allowlist "0xADRES1,0xADRES2"
#
# ÇALIŞTIRILACAK MAKİNE:
#   Bu script yalnızca bir kez, herhangi bir makinede çalıştırılır.
#   Çıktı dosyaları daha sonra her validator sunucusuna dağıtılır.
#
# ÖNKOŞULLAR:
#   - validators-template.yaml dosyasındaki PLACEHOLDER değerleri
#     gerçek değerlerle değiştirilmiş olmalıdır.
#   - Repo kökünde: cargo build --release -p sui
# ==============================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
TEMPLATE="${SCRIPT_DIR}/validators-template.yaml"
OUTPUT_DIR="${SCRIPT_DIR}/genesis-output"

# Argüman ayrıştırma
HOSTNAMES=""
PUBLISH_ALLOWLIST=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --hostnames)         HOSTNAMES="$2";         shift 2 ;;
        --publish-allowlist) PUBLISH_ALLOWLIST="$2"; shift 2 ;;
        *) echo "Bilinmeyen argüman: $1"; exit 1 ;;
    esac
done

# ──────────────────────────────────────────────
# 1. Sui binary kontrolü
# ──────────────────────────────────────────────
LOCAL_SUI="${REPO_ROOT}/target/release/sui"
if [[ -x "${LOCAL_SUI}" ]]; then
    SUI_BIN="${LOCAL_SUI}"
    echo "[OK] sui binary bulundu: ${SUI_BIN}"
else
    echo ""
    echo "HATA: Derlenmiş sui binary bulunamadı."
    echo "Önce şunu çalıştırın:"
    echo "  cargo build --release -p sui"
    echo ""
    exit 1
fi

# ──────────────────────────────────────────────
# 2. Template kontrolleri
# ──────────────────────────────────────────────
if [[ ! -f "${TEMPLATE}" ]]; then
    echo "HATA: ${TEMPLATE} bulunamadı."
    exit 1
fi

if grep -q "PLACEHOLDER" "${TEMPLATE}"; then
    echo ""
    echo "HATA: validators-template.yaml içinde doldurulmamış PLACEHOLDER değerleri var."
    echo "Değiştirmeniz gereken alanlar:"
    grep -n "PLACEHOLDER" "${TEMPLATE}" | sed 's/^/  /'
    echo ""
    exit 1
fi

# ──────────────────────────────────────────────
# 3. Genesis üret
# ──────────────────────────────────────────────
echo ""
echo "=== Genesis üretiliyor ==="
mkdir -p "${OUTPUT_DIR}"

"${SUI_BIN}" genesis \
    --from-config "${TEMPLATE}" \
    --working-dir "${OUTPUT_DIR}" \
    --force

echo "[OK] Genesis tamamlandı."
echo "     genesis.blob : ${OUTPUT_DIR}/genesis.blob"
echo "     network.yaml : ${OUTPUT_DIR}/network.yaml"

# ──────────────────────────────────────────────
# 4. Validator config'leri çıkar ve patch et
# ──────────────────────────────────────────────
echo ""
echo "=== Validator config dosyaları üretiliyor ==="

EXTRACT_ARGS=(
    --network-config "${OUTPUT_DIR}/network.yaml"
    --genesis-blob   "${OUTPUT_DIR}/genesis.blob"
    --output-dir     "${OUTPUT_DIR}"
)

[[ -n "${HOSTNAMES}" ]]         && EXTRACT_ARGS+=(--hostnames         "${HOSTNAMES}")
[[ -n "${PUBLISH_ALLOWLIST}" ]] && EXTRACT_ARGS+=(--publish-allowlist "${PUBLISH_ALLOWLIST}")

python3 "${SCRIPT_DIR}/extract-prod-configs.py" "${EXTRACT_ARGS[@]}"

# ──────────────────────────────────────────────
# 5. Özet
# ──────────────────────────────────────────────
echo ""
echo "======================================================"
echo "  Genesis başarıyla üretildi!"
echo "======================================================"
echo ""
echo "  Çıktı dizini: ${OUTPUT_DIR}"
ls -lh "${OUTPUT_DIR}"/*.yaml "${OUTPUT_DIR}/genesis.blob" 2>/dev/null | awk '{print "  " $NF, "("$5")"}'
echo ""
echo "  genesis.blob SHA256:"
sha256sum "${OUTPUT_DIR}/genesis.blob" | awk '{print "  " $0}'
echo ""
echo "  Tüm validator sunucularında bu SHA256 değeri aynı olmalıdır."
echo "======================================================"

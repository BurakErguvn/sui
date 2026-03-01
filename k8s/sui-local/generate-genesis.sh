#!/usr/bin/env bash
# Sui Private Chain - K8s Genesis & Manifest Generator
# Bu script genesis blob ve validator config'lerini üretir,
# ardından Kubernetes manifest dosyalarını oluşturur.
#
# Gereksinimler:
#   - sui CLI: repo'dan build edilmiş olmalı (cargo build --release -p sui)
#   - python3

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
GENESIS_DIR="${SCRIPT_DIR}/genesis/files"
TEMPLATE="${SCRIPT_DIR}/genesis/validators-template.yaml"

# Yerel binary'yi kullan — sistem binary'si eski olabilir ve yanlış protocol version üretebilir
LOCAL_SUI="${REPO_ROOT}/target/release/sui"
if [[ -x "${LOCAL_SUI}" ]]; then
    SUI_BIN="${LOCAL_SUI}"
    echo "==> Yerel sui binary kullanılıyor: ${LOCAL_SUI}"
else
    echo "HATA: ${LOCAL_SUI} bulunamadı."
    echo "Önce şunu çalıştırın: cargo build --release -p sui"
    exit 1
fi

echo "==> Genesis output dizini temizleniyor: ${GENESIS_DIR}"
rm -rf "${GENESIS_DIR}"
mkdir -p "${GENESIS_DIR}"

echo "==> Sui genesis çalıştırılıyor..."
"${SUI_BIN}" genesis \
    --from-config "${TEMPLATE}" \
    --working-dir "${GENESIS_DIR}" \
    --force

echo "==> Validator config'leri network.yaml'dan çıkarılıyor ve K8s manifest'leri üretiliyor..."
python3 "${SCRIPT_DIR}/genesis/extract-configs.py" \
    --network-config "${GENESIS_DIR}/network.yaml" \
    --genesis-blob   "${GENESIS_DIR}/genesis.blob" \
    --output-dir     "${SCRIPT_DIR}"

echo ""
echo "==> Tamamlandı! Oluşturulan K8s manifests:"
ls -lh "${SCRIPT_DIR}"/01-genesis-configmap.yaml \
       "${SCRIPT_DIR}"/02-validator-configs-secret.yaml
echo ""
echo "==> Cluster'a uygulamak için:"
echo "    kubectl apply -f ${SCRIPT_DIR}/"

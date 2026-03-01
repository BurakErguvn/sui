#!/usr/bin/env python3
"""
Sui Private Chain - K8s Manifest Generator

network.yaml'dan validator config'leri çıkarır ve:
  - 01-genesis-configmap.yaml         (genesis.blob içerir)
  - 02-validator-configs-secret.yaml  (4 validator config, tek Secret içinde)
dosyalarını üretir.

StatefulSet init container, pod ordinal'ına göre doğru config dosyasını seçer:
  validator-0.yaml, validator-1.yaml, validator-2.yaml, validator-3.yaml
"""

import argparse
import base64
import os
import sys
import yaml


GENESIS_BLOB_PATH = "/opt/sui/config/genesis.blob"
AUTHORITIES_DB_PATH = "/opt/sui/db/authorities_db"
CONSENSUS_DB_PATH = "/opt/sui/db/consensus_db"


def patch_validator_config(config: dict, index: int) -> dict:
    """
    Validator config'ini K8s ortamına göre günceller.
    """
    patched = dict(config)

    patched["db-path"] = AUTHORITIES_DB_PATH
    patched["genesis"] = {"genesis-file-location": GENESIS_BLOB_PATH}

    p2p = dict(patched.get("p2p-config", {}))
    p2p["listen-address"] = "0.0.0.0:8084"
    p2p["external-address"] = f"/dns/validator-{index}.sui-validators/udp/8084"
    p2p.setdefault("anemo-config", {})["max-concurrent-connections"] = 0
    patched["p2p-config"] = p2p

    patched["network-address"] = "/ip4/0.0.0.0/tcp/8080/http"
    patched["metrics-address"] = "0.0.0.0:9184"
    patched["admin-interface-port"] = 1337
    patched["json-rpc-address"] = "0.0.0.0:9000"

    consensus = dict(patched.get("consensus-config", {}))
    consensus["db-path"] = CONSENSUS_DB_PATH
    patched["consensus-config"] = consensus

    patched["authority-store-pruning-config"] = {
        "num-epochs-to-retain": 0,
        "num-epochs-to-retain-for-checkpoints": 2,
    }

    patched["checkpoint-executor-config"] = {
        "checkpoint-execution-max-concurrency": 200,
        "local-execution-timeout-sec": 10,
    }

    return patched


def make_genesis_configmap(genesis_blob_path: str) -> dict:
    """genesis.blob içeren K8s ConfigMap oluşturur."""
    with open(genesis_blob_path, "rb") as f:
        blob_b64 = base64.b64encode(f.read()).decode("utf-8")

    return {
        "apiVersion": "v1",
        "kind": "ConfigMap",
        "metadata": {
            "name": "sui-genesis",
            "namespace": "sui-private",
        },
        "binaryData": {
            "genesis.blob": blob_b64,
        },
    }


def make_validator_configs_secret(validator_configs: list) -> dict:
    """
    Tüm validator config'lerini tek bir K8s Secret içinde toplar.
    StatefulSet init container, pod ordinal'ına göre doğru dosyayı seçer.
    """
    data = {}
    for i, cfg in enumerate(validator_configs):
        cfg_yaml = yaml.dump(cfg, default_flow_style=False, allow_unicode=True)
        data[f"validator-{i}.yaml"] = base64.b64encode(
            cfg_yaml.encode("utf-8")
        ).decode("utf-8")

    return {
        "apiVersion": "v1",
        "kind": "Secret",
        "metadata": {
            "name": "sui-validator-configs",
            "namespace": "sui-private",
        },
        "type": "Opaque",
        "data": data,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--network-config", required=True, help="network.yaml path")
    parser.add_argument("--genesis-blob", required=True, help="genesis.blob path")
    parser.add_argument("--output-dir", required=True, help="K8s YAML çıktı dizini")
    args = parser.parse_args()

    with open(args.network_config, "r") as f:
        network_config = yaml.safe_load(f)

    validator_configs_raw = network_config.get("validator_configs", [])
    if not validator_configs_raw:
        print("HATA: network.yaml içinde 'validator_configs' bulunamadı.", file=sys.stderr)
        sys.exit(1)

    print(f"  {len(validator_configs_raw)} validator config bulundu.")

    patched_configs = [
        patch_validator_config(cfg, i)
        for i, cfg in enumerate(validator_configs_raw)
    ]

    # 01-genesis-configmap.yaml
    genesis_cm = make_genesis_configmap(args.genesis_blob)
    out_path = os.path.join(args.output_dir, "01-genesis-configmap.yaml")
    with open(out_path, "w") as f:
        yaml.dump(genesis_cm, f, default_flow_style=False, allow_unicode=True)
    print(f"  Yazıldı: {out_path}")

    # 02-validator-configs-secret.yaml (tek Secret, 4 key içerir)
    secret = make_validator_configs_secret(patched_configs)
    out_path = os.path.join(args.output_dir, "02-validator-configs-secret.yaml")
    with open(out_path, "w") as f:
        yaml.dump(secret, f, default_flow_style=False, allow_unicode=True)
    print(f"  Yazıldı: {out_path}")


if __name__ == "__main__":
    main()

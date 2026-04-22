#!/usr/bin/env python3
"""
Sui Private Chain — Production Config Extractor

network.yaml'dan validator config'leri çıkarır ve her bir sunucu için
/etc/sui/validator.yaml formatında ayrı dosyalar üretir.

Çıktı dizini yapısı:
  output/
    genesis.blob          (kopyalanır)
    validator-0.yaml
    validator-1.yaml
    validator-2.yaml
    validator-3.yaml

Her dosyayı ilgili sunucuya kopyalayın:
  scp output/genesis.blob    validator-N:/etc/sui/genesis.blob
  scp output/validator-N.yaml validator-N:/etc/sui/validator.yaml
"""

import argparse
import os
import shutil
import sys
import yaml


# Sunuculardaki sabit yollar
DB_PATH            = "/var/sui/db/authorities_db"
CONSENSUS_DB_PATH  = "/var/sui/db/consensus_db"
GENESIS_BLOB_PATH  = "/etc/sui/genesis.blob"


def patch_validator_config(config: dict, index: int, hostnames: list, allowlist: list) -> dict:
    """
    network.yaml'dan gelen ham validator config'ini üretim ortamına göre düzenler.

    Değiştirilenler:
      - db-path, consensus db-path → /var/sui/db/
      - genesis-file-location      → /etc/sui/genesis.blob
      - network-address            → 0.0.0.0 (tüm arayüzleri dinle)
      - p2p external-address       → sunucunun gerçek hostname/IP'si
      - metrics, json-rpc, admin   → standart portlar
      - transaction-deny-config    → publish allowlist
    """
    patched = dict(config)

    patched["db-path"] = DB_PATH
    patched["genesis"] = {"genesis-file-location": GENESIS_BLOB_PATH}
    patched["network-address"] = "/ip4/0.0.0.0/tcp/8080/http"
    patched["metrics-address"] = "0.0.0.0:9184"
    patched["admin-interface-port"] = 1337
    patched["json-rpc-address"] = "0.0.0.0:9000"

    # P2P: hem dinleme hem de dış adres
    ext_host = hostnames[index] if index < len(hostnames) else f"PLACEHOLDER_V{index}_HOST"
    p2p = dict(patched.get("p2p-config", {}))
    p2p["listen-address"] = "0.0.0.0:8084"
    p2p["external-address"] = f"/dns/{ext_host}/udp/8084"
    p2p.setdefault("anemo-config", {})["max-concurrent-connections"] = 0
    patched["p2p-config"] = p2p

    # Consensus DB
    consensus = dict(patched.get("consensus-config", {}))
    consensus["db-path"] = CONSENSUS_DB_PATH
    patched["consensus-config"] = consensus

    # Storage pruning
    patched["authority-store-pruning-config"] = {
        "num-epochs-to-retain": 2,
        "num-epochs-to-retain-for-checkpoints": 2,
        "num-latest-epoch-dbs-to-retain": 3,
    }

    # Checkpoint executor
    patched["checkpoint-executor-config"] = {
        "checkpoint-execution-max-concurrency": 200,
        "local-execution-timeout-sec": 30,
    }

    # Publish allowlist (feat/restricted-publish)
    if allowlist:
        patched["transaction-deny-config"] = {
            "publish-allowlist-enabled": True,
            "publish-allowlist": allowlist,
        }
    else:
        # Allowlist tanımlı değilse mevcut deny config'i koru
        patched.setdefault("transaction-deny-config", {})

    return patched


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--network-config", required=True,
                        help="sui genesis çıktısı: network.yaml yolu")
    parser.add_argument("--genesis-blob", required=True,
                        help="sui genesis çıktısı: genesis.blob yolu")
    parser.add_argument("--output-dir", required=True,
                        help="Üretilen dosyaların yazılacağı klasör")
    parser.add_argument("--hostnames", default="",
                        help="Virgülle ayrılmış validator hostname'leri, sırayla: v0,v1,v2,v3")
    parser.add_argument("--publish-allowlist", default="",
                        help="Virgülle ayrılmış izinli Sui adresleri (0x...)")
    args = parser.parse_args()

    hostnames = [h.strip() for h in args.hostnames.split(",") if h.strip()]
    allowlist  = [a.strip() for a in args.publish_allowlist.split(",") if a.strip()]

    os.makedirs(args.output_dir, exist_ok=True)

    # network.yaml oku
    with open(args.network_config, "r") as f:
        network_config = yaml.safe_load(f)

    validator_configs = network_config.get("validator_configs", [])
    if not validator_configs:
        print("HATA: network.yaml içinde 'validator_configs' bulunamadı.", file=sys.stderr)
        sys.exit(1)

    print(f"  {len(validator_configs)} validator config bulundu.")

    # genesis.blob'u çıktı dizinine kopyala
    blob_out = os.path.join(args.output_dir, "genesis.blob")
    shutil.copy2(args.genesis_blob, blob_out)
    print(f"  Kopyalandı: {blob_out}")

    # Her validator için ayrı YAML dosyası üret
    for i, cfg in enumerate(validator_configs):
        patched = patch_validator_config(cfg, i, hostnames, allowlist)
        out_path = os.path.join(args.output_dir, f"validator-{i}.yaml")
        with open(out_path, "w") as f:
            yaml.dump(patched, f, default_flow_style=False, allow_unicode=True)
        print(f"  Yazıldı: {out_path}")

    print()
    print("Sonraki adım — her dosyayı ilgili sunucuya kopyalayın:")
    for i in range(len(validator_configs)):
        host = hostnames[i] if i < len(hostnames) else f"<validator-{i}-ip>"
        print(f"  scp {args.output_dir}/genesis.blob     {host}:/etc/sui/genesis.blob")
        print(f"  scp {args.output_dir}/validator-{i}.yaml {host}:/etc/sui/validator.yaml")


if __name__ == "__main__":
    main()

# Sui Private Chain — Üretim Sunucu Kurulum Rehberi

Bu rehber, 4 validator node içeren Sui private chain'inin gerçek sunuculara kurulumunu açıklar.

---

## İçindekiler

1. [Mimari](#mimari)
2. [Ön Koşullar](#ön-koşullar)
3. [Adım 1: Derleme](#adım-1-derleme)
4. [Adım 2: Genesis Hazırlığı](#adım-2-genesis-hazırlığı)
5. [Adım 3: Genesis Üretimi](#adım-3-genesis-üretimi)
6. [Adım 4: Sunuculara Dağıtım](#adım-4-sunuculara-dağıtım)
7. [Adım 5: Systemd Servisi Kurulumu](#adım-5-systemd-servisi-kurulumu)
8. [Adım 6: Ağı Başlatma](#adım-6-ağı-başlatma)
9. [İzleme](#i̇zleme)
10. [Operasyon Komutları](#operasyon-komutları)
11. [İzinsiz Ağa Geçiş](#i̇zinsiz-ağa-geçiş)
12. [Sorun Giderme](#sorun-giderme)
13. [Ekonomi Detayları](economics.md)

---

## Mimari

```
┌─────────────────────────────────────────────────────────┐
│                   Sui Private Chain                      │
│                                                          │
│  ┌───────────┐  ┌───────────┐  ┌───────────┐  ┌───────┐ │
│  │validator-0│  │validator-1│  │validator-2│  │val-3  │ │
│  │           │◄─┤           │◄─┤           │◄─┤       │ │
│  │ TCP 8080  │  │ TCP 8080  │  │ TCP 8080  │  │ ...   │ │
│  │ UDP 8084  │  │ UDP 8084  │  │ UDP 8084  │  │       │ │
│  │ TCP 8083  │  │ TCP 8083  │  │ TCP 8083  │  │       │ │
│  └───────────┘  └───────────┘  └───────────┘  └───────┘ │
└─────────────────────────────────────────────────────────┘
```

**Kullanılan portlar (her sunucuda):**

| Port | Protokol | Amaç |
|------|----------|-------|
| 8080 | TCP | Validator ağ / JSON-RPC |
| 8083 | TCP | Consensus (Mysticeti) |
| 8084 | UDP | P2P (Anemo/QUIC) |
| 9184 | TCP | Prometheus metrikleri |
| 9000 | TCP | JSON-RPC (istemciler) |

---

## Ön Koşullar

### Sunucu Gereksinimleri (her validator için)

| Kaynak | Minimum | Önerilen |
|--------|---------|----------|
| CPU | 8 çekirdek | 16+ çekirdek |
| RAM | 32 GB | 64+ GB |
| Disk | 500 GB NVMe SSD | 2 TB NVMe SSD |
| Ağ | 100 Mbps | 1 Gbps |
| OS | Ubuntu 22.04 LTS | Ubuntu 22.04 LTS |

### Yazılım Gereksinimleri

```bash
# Her validator sunucusunda:
sudo apt update
sudo apt install -y curl git build-essential pkg-config libssl-dev python3

# Rust (derleme makinesi için):
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source ~/.cargo/env
```

### DNS / Ağ Yapılandırması

Her validator için bir hostname veya sabit IP adresi gereklidir.
Tüm validator'lar birbirinin portlarına (8080, 8083, 8084) erişebilmelidir.

**Firewall kuralları (her sunucuda):**
```bash
# Validator'lar arası iletişim
ufw allow from <V0_IP> to any port 8080,8083
ufw allow from <V1_IP> to any port 8080,8083
ufw allow from <V2_IP> to any port 8080,8083
ufw allow from <V3_IP> to any port 8080,8083

# P2P UDP
ufw allow 8084/udp

# İstemciler için JSON-RPC (opsiyonel, gerektiğinde açın)
ufw allow 9000/tcp

# Prometheus (iç ağdan erişim)
ufw allow from <MONITORING_IP> to any port 9184
```

---

## Adım 1: Derleme

Bu adım yalnızca bir makinede yapılır. Derlenmiş binary tüm sunuculara kopyalanır.

```bash
# Repoyu klonlayın (veya mevcut çalışma dizinini kullanın)
git clone <repo-url>
cd sui
git checkout feat/restricted-publish

# Release build — bu uzun sürer (~20-30 dakika)
cargo build --release -p sui

# Binary konumu
ls -lh target/release/sui
```

> **Not:** Hedef sunucu mimarisi (x86_64/arm64) ile derleme makinesi eşleşmelidir.
> Farklı mimariler için cross-compilation gerekir.

---

## Adım 2: Genesis Hazırlığı

### Hazine Adresi Oluşturma

```bash
# Yeni bir Sui adresi ve anahtar çifti oluştur
./target/release/sui keytool generate ed25519

# Çıktı örneği:
# Address: 0x1234...abcd
# KeyScheme: ed25519
# Recovery phrase: word1 word2 ... word24
```

**Recovery phrase'i güvenli bir yerde saklayın.**

### validators-template.yaml Düzenleme

`deployment/genesis/validators-template.yaml` dosyasında aşağıdaki alanları doldurun:

```bash
# Düzenle
vim deployment/genesis/validators-template.yaml
```

Değiştirilecek alanlar:

| Placeholder | Değer |
|-------------|-------|
| `PLACEHOLDER_HAZINE_ADRESI` | Hazine Sui adresi (0x...) |
| `PLACEHOLDER_V0_HOST` | validator-0 hostname veya IP |
| `PLACEHOLDER_V1_HOST` | validator-1 hostname veya IP |
| `PLACEHOLDER_V2_HOST` | validator-2 hostname veya IP |
| `PLACEHOLDER_V3_HOST` | validator-3 hostname veya IP |

**IP adresi kullanıyorsanız** `dns` yerine `ip4` kullanın:
```yaml
# DNS ile:
network_address: /dns/validator-0.mychain.com/tcp/8080/http

# IP ile:
network_address: /ip4/1.2.3.4/tcp/8080/http
```

---

## Adım 3: Genesis Üretimi

Bu adım yalnızca bir kez, herhangi bir makinede çalıştırılır.

```bash
cd deployment/genesis

# Tüm placeholder'ları doldurduktan sonra:
./generate-genesis.sh \
  --hostnames "v0.mychain.com,v1.mychain.com,v2.mychain.com,v3.mychain.com" \
  --publish-allowlist "0xEKIP_ADRES_1,0xEKIP_ADRES_2"
```

**Çıktı dosyaları** (`genesis-output/` dizinine üretilir):

```
genesis-output/
├── genesis.blob        ← tüm sunuculara kopyalanacak
├── network.yaml        ← kayıt amaçlı sakla, asla yayınlama (özel anahtarlar içerir)
├── validator-0.yaml    ← validator-0 sunucusuna kopyalanacak
├── validator-1.yaml    ← validator-1 sunucusuna kopyalanacak
├── validator-2.yaml    ← validator-2 sunucusuna kopyalanacak
└── validator-3.yaml    ← validator-3 sunucusuna kopyalanacak
```

**SHA256 doğrulaması** — genesis.blob her sunucuda aynı olmalıdır:
```bash
sha256sum genesis-output/genesis.blob
```

---

## Adım 4: Sunuculara Dağıtım

Her validator sunucusunda dizin yapısını hazırlayın:

```bash
# Her sunucuda (validator-N olarak):
sudo mkdir -p /etc/sui /var/sui/db/authorities_db /var/sui/db/consensus_db
sudo useradd -r -s /bin/false sui
sudo chown -R sui:sui /etc/sui /var/sui
```

Derleme ve genesis makinenizden dağıtımı yapın:

```bash
# Binary
scp target/release/sui  <VALIDATOR_N_HOST>:/usr/local/bin/sui

# Genesis blob (tüm sunuculara aynı dosya)
for HOST in v0.mychain.com v1.mychain.com v2.mychain.com v3.mychain.com; do
  scp deployment/genesis/genesis-output/genesis.blob ${HOST}:/etc/sui/genesis.blob
done

# Her sunucuya kendi config dosyası
scp deployment/genesis/genesis-output/validator-0.yaml  v0.mychain.com:/etc/sui/validator.yaml
scp deployment/genesis/genesis-output/validator-1.yaml  v1.mychain.com:/etc/sui/validator.yaml
scp deployment/genesis/genesis-output/validator-2.yaml  v2.mychain.com:/etc/sui/validator.yaml
scp deployment/genesis/genesis-output/validator-3.yaml  v3.mychain.com:/etc/sui/validator.yaml
```

Her sunucuda SHA256 doğrulaması:
```bash
sha256sum /etc/sui/genesis.blob
# Tüm sunucularda çıktı aynı olmalıdır
```

---

## Adım 5: Systemd Servisi Kurulumu

Her validator sunucusunda:

```bash
sudo tee /etc/systemd/system/sui-validator.service > /dev/null << 'EOF'
[Unit]
Description=Sui Validator Node
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=sui
Group=sui
ExecStart=/usr/local/bin/sui start --config-path /etc/sui/validator.yaml
Restart=on-failure
RestartSec=5s
LimitNOFILE=65536

Environment=RUST_LOG=info,sui_network=debug,consensus=debug

# stdout/stderr journald'a yazılır
StandardOutput=journal
StandardError=journal
SyslogIdentifier=sui-validator

[Install]
WantedBy=multi-user.target
EOF

sudo systemctl daemon-reload
sudo systemctl enable sui-validator
```

---

## Adım 6: Ağı Başlatma

> **Önemli:** Tüm validator'lar aynı anda başlatılmalıdır.
> BFT konsensüsü için 4 validator'dan en az 3'ünün (⌊2/3 × 4⌋ + 1) çevrimiçi olması gerekir.

Tüm sunucularda aynı anda:

```bash
sudo systemctl start sui-validator
```

Logları izleyin:

```bash
# Canlı log takibi
sudo journalctl -u sui-validator -f

# İlk başarılı konsensüs logları şuna benzer görünür:
# [consensus] Committed block ... round=1
# [sui_core] Executed checkpoint ... sequence_number=1
```

### Başarılı Başlatma Kontrolü

```bash
# RPC ile epoch ve checkpoint bilgisi sorgula
curl -s http://localhost:9000 \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"sui_getLatestCheckpointSequenceNumber","params":[]}' \
  | python3 -m json.tool

# P2P bağlantı sayısı (4 validator için 3 peer beklenir)
curl -s http://localhost:9184/metrics \
  | grep sui_quinn_network_peers
```

---

## İzleme

### Prometheus + Grafana (opsiyonel)

Her validator `/metrics` endpoint'i üzerinden metrikleri sunar (port 9184).

**Önemli metrikler:**

| Metrik | Açıklama |
|--------|----------|
| `last_executed_checkpoint` | İşlenen son checkpoint numarası |
| `current_epoch` | Aktif epoch numarası |
| `sui_quinn_network_peers` | Bağlı validator sayısı (3 olmalı) |
| `checkpoint_exec_sync_tps` | Saniyedeki işlem sayısı |
| `consensus_certifier_gc_round` | Konsensüs round numarası |

Prometheus `scrape_configs` örneği:

```yaml
scrape_configs:
  - job_name: sui-validators
    static_configs:
      - targets:
          - v0.mychain.com:9184
          - v1.mychain.com:9184
          - v2.mychain.com:9184
          - v3.mychain.com:9184
```

---

## Operasyon Komutları

### Validator Durdurma / Başlatma

```bash
# Durdur
sudo systemctl stop sui-validator

# Başlat
sudo systemctl start sui-validator

# Yeniden başlat
sudo systemctl restart sui-validator
```

### Log İnceleme

```bash
# Son 100 satır
sudo journalctl -u sui-validator -n 100

# Belirli zamandan itibaren
sudo journalctl -u sui-validator --since "2024-01-01 00:00:00"

# Hata filtresi
sudo journalctl -u sui-validator -p err
```

### Veritabanını Sıfırlama

> **Uyarı:** Bu işlem tüm yerel durumu siler. Ağ durumu diğer validator'lardan sync edilir.

```bash
sudo systemctl stop sui-validator
sudo rm -rf /var/sui/db/authorities_db /var/sui/db/consensus_db
sudo mkdir -p /var/sui/db/authorities_db /var/sui/db/consensus_db
sudo chown -R sui:sui /var/sui/db
sudo systemctl start sui-validator
```

### Publish Allowlist Güncelleme

`/etc/sui/validator.yaml` içindeki `transaction-deny-config` bölümünü düzenleyin:

```yaml
transaction-deny-config:
  publish-allowlist-enabled: true
  publish-allowlist:
    - "0xYENI_ADRES"
    - "0xMEVCUT_ADRES"
```

Değişiklik için validator'ı yeniden başlatın:

```bash
sudo systemctl restart sui-validator
```

---

## İzinsiz Ağa Geçiş

Ekibiniz dışına yayın izni açmak için her validator'da:

```bash
# /etc/sui/validator.yaml içindeki transaction-deny-config bölümünü kaldırın
# veya:
sudo sed -i '/transaction-deny-config/,/publish-allowlist:/{ /publish-allowlist-enabled:/d; /publish-allowlist:/,/^[^ ]/{ /- "0x/d } }' /etc/sui/validator.yaml
```

Daha güvenli yöntem — dosyayı elle düzenleyin:

```bash
sudo nano /etc/sui/validator.yaml
# transaction-deny-config bölümünü silin veya:
# publish-allowlist-enabled: false yapın
sudo systemctl restart sui-validator
```

---

## Sorun Giderme

### Validator başlamıyor

```bash
# Detaylı hata için:
sudo journalctl -u sui-validator -n 50 -p err

# Config dosyası geçerliliği kontrolü:
sui start --config-path /etc/sui/validator.yaml --dry-run 2>&1 | head -20
```

### Konsensüs oluşmuyor (checkpoint artmıyor)

- En az 3/4 validator'ın çevrimiçi olduğunu doğrulayın
- P2P bağlantılarını kontrol edin: `curl localhost:9184/metrics | grep peers`
- Tüm sunucularda `genesis.blob` SHA256 değerinin aynı olduğunu doğrulayın

### "Genesis mismatch" hatası

Tüm sunucularda genesis.blob doğrulaması:
```bash
sha256sum /etc/sui/genesis.blob
```
Değerler eşleşmiyorsa doğru genesis.blob'u yeniden kopyalayın.

### Disk dolması

Pruning ayarlarını kontrol edin (`/etc/sui/validator.yaml`):
```yaml
authority-store-pruning-config:
  num-epochs-to-retain: 2   # daha düşük bir değer deneyin
```

---

## Ekonomi Özeti

| Parametre | Değer |
|-----------|-------|
| Toplam arz | 10.000.000.000 SUI |
| Validator self-stake (her biri) | 30.000.000 SUI |
| Ekip hazinesi | 1.000.000.000 SUI |
| Stake subsidy fonu | 8.880.000.000 SUI |
| İlk epoch ödülü | 3.735.300 SUI/epoch |
| Azalma periyodu | 365 epoch (~1 yıl) |
| Azalma oranı | %10 |
| Epoch süresi | 1 gün |
| Fon ömrü | ~10 yıl / 3.650 epoch (toplam ödeme ≈ 8.88B = fon) |

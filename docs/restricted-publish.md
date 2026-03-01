# Restricted Publish — Akıllı Kontrat Yayınlama Kısıtlaması

**Branch:** `feat/restricted-publish`
**Temel alınan Sui sürümü:** `v1.63.4`
**Temel commit:** `363bb937dc`

---

## Genel Bakış

Bu branch, Sui private chain'e **publish allowlist** özelliği ekler.
Varsayılan olarak Sui'de herhangi bir adres akıllı kontrat (`Move package`) yayınlayabilir.
Bu özellik etkinleştirildiğinde, yalnızca `publish-allowlist` içinde tanımlı adresler `sui client publish` komutunu başarıyla çalıştırabilir.

---

## Değiştirilen Dosyalar

### `crates/sui-config/src/transaction_deny_config.rs`

Validatörlerin okuduğu `validator.yaml` config yapısına üç yeni alan eklendi:

| Alan | Tür | Açıklama |
|------|-----|----------|
| `publish_allowlist_enabled` | `bool` | `true` olduğunda allowlist aktif olur. Varsayılan: `false` |
| `publish_allowlist` | `Vec<SuiAddress>` | İzin verilen adres listesi |
| `publish_allowlist_set` | `OnceCell<HashSet<SuiAddress>>` | O(1) arama için bellekte tutulan önbellek (serileştirilmez) |

Eklenen public API:

```rust
// Getter metodları
fn get_publish_allowlist(&self) -> &HashSet<SuiAddress>
fn publish_allowlist_enabled(&self) -> bool

// Builder metodları
fn enable_publish_allowlist(self) -> Self
fn add_publish_allowed_address(self, address: SuiAddress) -> Self
```

### `crates/sui-transaction-checks/src/deny.rs`

`check_disabled_features` fonksiyonuna allowlist kontrolü eklendi.
Kontrol **işlem imzalama aşamasında** (pre-consensus) gerçekleşir — böylece yetkisiz girişimler gas harcanmadan reddedilir.

**Eklenen mantık:**

```
Eğer publish_allowlist_enabled = true
    VE komut Command::Publish ise
    VE tx.sender() listede YOK ise
        → İşlemi reddet
```

Erken çıkış koruması da güncellendi: eğer allowlist aktifse ve diğer kısıtlamalar yoksa dahi komut döngüsüne girilir.

---

## Mimari Not — Neden Bu Katman?

Sui'de işlem kısıtlamaları için iki yer vardır:

1. **`sui-transaction-checks/deny.rs`** — İmzalama anında (validator tarafında, konsensüs öncesi). Bu branch burayı kullanır.
2. **`sui-execution/…/execution.rs`** — Move VM çalışma anında (konsensüs sonrası).

Allowlist kontrolünü imzalama aşamasına koymak tercih edilir çünkü:
- Yetkisiz publish denemesi **gas harcamadan** reddedilir.
- Validatör, işlemi konsensüse taşımaz; ağ kaynakları tüketilmez.

---

## Konfigürasyon

Her validatörün `validator.yaml` dosyasında `transaction-deny-config` bölümüne aşağıdaki alanlar eklenir:

```yaml
transaction-deny-config:
  publish-allowlist-enabled: true
  publish-allowlist:
    - "0xEKIP_ADRES_1"
    - "0xEKIP_ADRES_2"
    - "0xEKIP_ADRES_3"
```

> **Not:** `publish-allowlist-enabled: false` veya bu bölüm hiç tanımlı değilse özellik devre dışıdır ve mevcut davranış değişmez.

Validatörler config değişikliği sonrası yeniden başlatılmalıdır.

### Kubernetes Ortamında (kind)

`k8s/sui-local/` altındaki Secret, `generate-genesis.sh` tarafından üretilir.
Config key'ini güncellemek için `extract-configs.py` çıktısına veya doğrudan Secret YAML'ına yukarıdaki alanlar eklenmeli, ardından:

```bash
kubectl apply -f k8s/sui-local/02-validator-configs-secret.yaml
kubectl delete pods -n sui-private -l app=sui-validator --force --grace-period=0
```

---

## Hata Mesajı

Yetkisiz bir adres publish denediğinde aldığı hata:

```
TransactionDenied: Address "0x..." is not authorized to publish packages on this chain
```

---

## Kapsam Dışı

| Durum | Davranış |
|-------|----------|
| `Command::Upgrade` | Allowlist tarafından kısıtlanmaz. Upgrade, zaten publish etmiş bir paketin sahibine özgüdür. |
| `Command::MoveCall` | Kısıtlanmaz. Mevcut paketleri çağırma herkes için açıktır. |
| `package_publish_disabled: true` | Bu bayrakla birlikte kullanılabilir. `package_publish_disabled` tüm publish'leri engeller; allowlist sadece seçili adreslere izin verir. |

---

## Test

```bash
# Derleme kontrolü
~/.cargo/bin/cargo check -p sui-config -p sui-transaction-checks

# Birim testleri
SUI_SKIP_SIMTESTS=1 ~/.cargo/bin/cargo test -p sui-config -p sui-transaction-checks
# Beklenen: 9 passed, 0 failed
```

---

## Özet — Değişiklik Büyüklüğü

```
crates/sui-config/src/transaction_deny_config.rs   +31 satır
crates/sui-transaction-checks/src/deny.rs          +16 satır
──────────────────────────────────────────────────────────────
Toplam                                             +47 satır
```

Mevcut hiçbir davranış değiştirilmedi; yalnızca yeni opt-in alanlar eklendi.

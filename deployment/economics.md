# Sui Private Chain — Tokenomik Detayları

Bu belge, 10 yıllık ömür için optimize edilmiş stake subsidy parametrelerini, yıllık ödeme projeksiyonlarını ve validator ekonomisini açıklar.

---

## İçindekiler

1. [Token Dağılımı](#1-token-dağılımı)
2. [Stake Subsidy Formülü](#2-stake-subsidy-formülü)
3. [Parametre Seçim Mantığı](#3-parametre-seçim-mantığı)
4. [Yıllık Ödeme Projeksiyonu](#4-yıllık-ödeme-projeksiyonu)
5. [Fon Bakiyesi Projeksiyonu](#5-fon-bakiyesi-projeksiyonu)
6. [Validator Ekonomisi](#6-validator-ekonomisi)
7. [Gas Fiyatı Mekanizması](#7-gas-fiyatı-mekanizması)
8. [İzinsiz Ağa Geçiş](#8-izinsiz-ağa-geçiş)

---

## 1. Token Dağılımı

Sui protokolü toplam arzı **10.000.000.000 SUI** ile sabitlenmiştir (genesis blokta basılır, sonradan artırılamaz).

| Havuz | SUI | MIST | Oran |
|-------|-----|------|------|
| Validator self-stake (4 × 30M) | 120.000.000 | `120_000_000_000_000_000` | %1,20 |
| Ekip hazinesi | 1.000.000.000 | `1_000_000_000_000_000_000` | %10,00 |
| Stake subsidy fonu | 8.880.000.000 | `8_880_000_000_000_000_000` | %88,80 |
| **TOPLAM** | **10.000.000.000** | `10_000_000_000_000_000_000` | **%100** |

> **Not:** 1 SUI = 1.000.000.000 MIST (9 sıfır). Protokol tüm hesaplamaları MIST cinsinden yapar.

### Neden bu dağılım?

- **30M SUI validator stake:** Sui mainnet minimum validator stake gereksinimiyle uyumlu; sybil saldırılarını ekonomik olarak anlamsız kılar.
- **1B SUI hazine:** Uzun vadeli geliştirme, audit, ekosistem teşvikleri için.
- **8.88B SUI subsidy fonu:** Proof-of-Stake güvenliğini sürdürecek validator ödülleri — tam 10 yıl

---

## 2. Stake Subsidy Formülü

Sui stake subsidy mekanizması geometrik seri modelini kullanır:

### Parametreler

| Sembol | Parametre | Genesis Alanı | Değer |
|--------|-----------|---------------|-------|
| `r` | Başlangıç epoch ödülü | `stake_subsidy_initial_distribution_amount` | 3.735.300 SUI |
| `p` | Azalma periyodu (epoch) | `stake_subsidy_period_length` | 365 |
| `d` | Azalma oranı | `stake_subsidy_decrease_rate` | 1000 bps = %10 |
| `N` | Toplam periyot sayısı = T/p | — | 10 |
| `T` | Hedef epoch sayısı | — | 3.650 |

### Toplam Ödeme Formülü

```
Toplam Ödeme = r × p × Σ(k=0 to N-1) (1-d)^k
             = r × p × (1 - (1-d)^N) / d
```

### Fon = Toplam Ödeme (tam 10 yıl)

```
8.880.000.000 = r × 365 × (1 - 0.90^10) / 0.10

8.880.000.000 = r × 365 × (1 - 0.3486784401) / 0.10

8.880.000.000 = r × 365 × 6.513215599

8.880.000.000 = r × 2.377.333.691

r = 8.880.000.000 / 2.377.333.691
r ≈ 3.735.300 SUI/epoch  ✓
```

### Geometrik Seri Özellikleri

Azalan geometrik seri `Σ a^k = (1 - a^N) / (1 - a)` formülünü kullanır.
`d = 0.10` ile `a = 1 - d = 0.90`:

```
(1 - 0.90^10) / (1 - 0.90) = (1 - 0.3487) / 0.10 = 6.513
```

Bu toplamın sonlu olması, fonun tam olarak tükenebileceğini garantiler.

---

## 3. Parametre Seçim Mantığı

### Neden p = 365?

Tam 10 yıl = 3.650 epoch için, **N = T/p'nin tam sayı olması gerekir** (kesirli periyot yaratmamak için).
3.650'nin tam bölenleri: 1, 2, 5, 10, 25, 50, 73, 146, **365**, 730.

`p = 365` (1 yılda bir azalma) en pratik seçenek:
- Anlaşılması kolay: "her yıl %10 azalır"
- Yıllık ödeme değişimi minimum şok oluşturur

### Farklı Periyotlar ile Karşılaştırma (d=%10 sabit)

| Periyot (p) | Epoch başı ödül (r) | Toplam periyot (N) | Yorum |
|-------------|--------------------|--------------------|-------|
| 73 (3 aylık) | ~3.735.300 ÷ ~1 | 50 | Çok sık azalma |
| 146 (6 aylık) | ~4.490.000 | 25 | Yarı yıllık |
| **365 (yıllık)** | **3.735.300** | **10** | **Önerilen** |
| 730 (2 yıllık) | ~5.240.000 | 5 | Uzun periyot |

> Farklı `p` değerleri için `r` değeri `Fund × d / (p × (1-(1-d)^(T/p)))` formülüyle hesaplanır.

---

## 4. Yıllık Ödeme Projeksiyonu

Her "yıl" 365 epoch'tur. Yıl başında `r` bir kez azalır.

| Yıl | Epoch Ödülü (SUI) | Yıllık Ödeme (SUI) | Kümülatif Ödeme (SUI) |
|-----|-------------------|--------------------|----------------------|
| 1 | 3.735.300 | 1.363.384.500 | 1.363.384.500 |
| 2 | 3.361.770 | 1.227.046.050 | 2.590.430.550 |
| 3 | 3.025.593 | 1.104.341.445 | 3.694.772.000 |
| 4 | 2.723.034 | 993.907.410 | 4.688.679.410 |
| 5 | 2.450.731 | 894.516.715 | 5.583.196.125 |
| 6 | 2.205.658 | 805.065.070 | 6.388.261.195 |
| 7 | 1.985.092 | 724.558.580 | 7.112.819.775 |
| 8 | 1.786.583 | 652.102.795 | 7.764.922.570 |
| 9 | 1.607.924 | 586.892.260 | 8.351.814.830 |
| 10 | 1.447.132 | 528.203.180 | 8.880.018.010 ≈ 8.880.000.000 |

> Küçük yuvarlama farkları genesis sisteminin tam MIST hesabından kaynaklanır.

---

## 5. Fon Bakiyesi Projeksiyonu

```
Fon Bakiyesi (yıl sonu)

8.88 B ┤▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓
7.52 B ┤           ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓
6.29 B ┤                    ▓▓▓▓▓▓▓▓▓▓▓▓
5.19 B ┤                           ▓▓▓▓▓▓
4.19 B ┤                                ▓▓
3.30 B ┤
2.49 B ┤
1.77 B ┤
1.12 B ┤
0.53 B ┤
0.00 B ┤
        Y0    Y2    Y4    Y6    Y8    Y10
```

| Yıl | Fon Bakiyesi (SUI) | Fonun Kalan Yüzdesi |
|-----|-------------------|---------------------|
| 0 (başlangıç) | 8.880.000.000 | %100,0 |
| 1 | 7.516.615.500 | %84,6 |
| 2 | 6.289.569.450 | %70,8 |
| 3 | 5.185.228.005 | %58,4 |
| 4 | 4.191.320.595 | %47,2 |
| 5 | 3.296.803.880 | %37,1 |
| 6 | 2.491.738.810 | %28,1 |
| 7 | 1.767.180.230 | %19,9 |
| 8 | 1.115.077.435 | %12,6 |
| 9 | 528.184.810 | %6,0 |
| 10 | ~0 | %0,0 |

---

## 6. Validator Ekonomisi

### Varsayımlar

- Toplam staked = 4 × 30M = **120M SUI** (başlangıçta yalnızca self-stake)
- Her validator eşit oy gücüne sahip (%25)
- Komisyon oranı: **%0** (tüm ödüller staker'lara gider)
- Delegasyon hesaba katılmamıştır (gerçek değerler delegasyona göre değişir)

### Epoch Başına Validator Ödülü

```
Validator başı ödül = Epoch subsidy × Validator oy gücü
                    = 3.735.300 × 0.25
                    = 933.825 SUI/epoch (Yıl 1)
```

### Yıllık Validator APY (Kaba Tahmin)

> Yalnızca stake subsidy baz alınmıştır. Gas ücretleri ek gelir kaynağıdır.

| Yıl | Epoch Ödülü (validator başı) | Yıllık Ödül (validator başı) | APY (30M stake) |
|-----|------------------------------|-------------------------------|-----------------|
| 1 | 933.825 SUI | 340.846.125 SUI | ~%1.136 |
| 2 | 840.443 SUI | 306.761.695 SUI | ~%1.022 |
| 3 | 756.398 SUI | 276.085.370 SUI | ~%920 |
| 5 | 612.683 SUI | 223.629.195 SUI | ~%745 |
| 10 | 361.783 SUI | 132.050.795 SUI | ~%440 |

> **Not:** Yüksek APY değerleri, küçük bir staked miktar (120M) karşısında büyük bir subsidy fonu (8.88B) olmasından kaynaklanır. Bu tasarım gereğidir: özel bir ağda ilk gelişme sürecini finanse eder.

> Delegatörler sisteme girdiğinde toplam staked miktar artar, APY otomatik olarak düşer — ek bir parametre değişikliği gerekmez.

### Gas Ücretleri (Ek Gelir)

- Her validator, işlediği işlemlerin gas ücretlerinin %100'ünü alır (komisyon=%0)
- Gas price: **1000 MIST = 0.000001 SUI** (işlem başına taban ücret son derece düşük)
- Başlangıçta yalnızca içsel kullanım olduğundan gas geliri ihmal edilebilir düzeydedir

---

## 7. Gas Fiyatı Mekanizması

### Sabit vs. Referans Fiyat

Sui'de gas fiyatı her epoch sonunda validator oylamasıyla belirlenir (reference gas price). Genesis'te başlangıç değeri:

```yaml
gas_price: 1000  # 1000 MIST = 0.000001 SUI per gas unit
```

Bu değer:
- Mainnet ile aynı taban fiyattır
- İşlem başına tipik maliyet: ~0.001–0.01 SUI (gas kullanımına göre)
- Özel ağda enflasyon baskısı olmadığından uzun süre sabit kalabilir

### Gas Fiyatı Neden Önemli?

Validator oy gücü stake ile değil protokol tarafından ölçülür; ancak gas price oylaması:
1. Çok düşük would → spam transaction riski
2. Çok yüksek → kullanıcı deneyimi olumsuz etkilenir

**Öneri:** Başlangıçta 1000 MIST'te bırakın, ihtiyaç doğrultusunda epoch başında validator.yaml'da `gas_price` güncellenerek oylanabilir.

---

## 8. İzinsiz Ağa Geçiş

Özel ağ aşamasında yalnızca onaylı adresler akıllı kontrat yayınlayabilir (`feat/restricted-publish`). İzinsiz ağa geçmek için:

### Kontrollü Geçiş Planı

1. **Hazırlık:** Ekosistem duyurusu yapın
2. **Her validator'da config güncelle:**

```yaml
# /etc/sui/validator.yaml içinde transaction-deny-config bölümünü kaldırın
# veya:
transaction-deny-config:
  publish-allowlist-enabled: false
```

3. **Yeniden başlat:**
```bash
sudo systemctl restart sui-validator
```

4. **Doğrula:** Yeni bir adres ile test `publish` işlemi yapın

> **Not:** Geçiş için herhangi bir on-chain governance mekanizması gerekmez — yalnızca validator.yaml düzenlemesi yeterlidir. Ancak tüm validator'ların aynı config'i kullanması önerilir (BFT tutarlılığı için).

### Geçiş Sonrası Ekonomi

- Daha fazla geliştiricinin akıllı kontrat yayınlaması → gas ücreti artar
- Delegasyon → toplam stake artar, APY makul seviyelere düşer
- Stake subsidy devamlılığı 10 yıl boyunca sürer (kalan fon miktarına göre)

---

## Özet Tablo

| Parametre | Değer | Birim |
|-----------|-------|-------|
| Toplam arz | 10.000.000.000 | SUI |
| Validator self-stake (her biri) | 30.000.000 | SUI |
| Ekip hazinesi | 1.000.000.000 | SUI |
| Stake subsidy fonu | 8.880.000.000 | SUI |
| Başlangıç epoch ödülü | 3.735.300 | SUI/epoch |
| Azalma periyodu | 365 | epoch/yıl |
| Azalma oranı | %10 | bps=1000 |
| Epoch süresi | 86.400.000 | ms (1 gün) |
| Fon ömrü | ~10 yıl | 3.650 epoch |
| Başlangıç gas fiyatı | 1.000 | MIST/gas unit |
| Validator komisyonu | %0 | — |
| Protokol versiyonu | 107 | — |

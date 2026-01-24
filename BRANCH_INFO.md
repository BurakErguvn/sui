# Hangi Branch Kullanmalıyım? / Which Branch Should I Use?

## Türkçe

### Ana Geliştirme Branch'i: `main`

Sui projesi için çalışırken **`main` branch'ini** kullanmalısınız. Bu branch, projenin en güncel ve kararlı geliştirme sürümünü içerir.

#### Neden `main` branch'i?

1. **En güncel kod**: `main` branch'i, projenin aktif geliştirme yapılan en güncel versiyonunu içerir
2. **Resmi geliştirme standardı**: CONTRIBUTING.md dosyasına göre, tüm yeni değişiklikler `main` branch'inden türetilmelidir
3. **Güncel sürüm**: Şu anki sürüm **v1.65.0** (sui_v1.65.0_1769214215_rel_notes etiketi ile işaretlenmiş)

#### Nasıl Kullanılır?

```bash
# main branch'ine geçiş yapın
git checkout main

# En güncel değişiklikleri çekin
git pull origin main

# Yeni bir özellik branch'i oluşturun (değişiklik yaparken)
git checkout -b feature/yeni-ozellik-adi
```

#### Önemli Notlar

- Doğrudan `main` branch'inde değişiklik yapmayın
- Yeni özellikler için `main`'den türetilmiş yeni bir branch oluşturun
- Pull request'lerinizi `main` branch'ine gönderin

---

## English

### Main Development Branch: `main`

When working on the Sui project, you should use the **`main` branch**. This branch contains the most current and stable development version of the project.

#### Why the `main` branch?

1. **Most up-to-date code**: The `main` branch contains the latest version where active development occurs
2. **Official development standard**: According to CONTRIBUTING.md, all new changes should be based on the `main` branch
3. **Current version**: The current version is **v1.65.0** (tagged as sui_v1.65.0_1769214215_rel_notes)

#### How to Use It?

```bash
# Switch to the main branch
git checkout main

# Pull the latest changes
git pull origin main

# Create a new feature branch (when making changes)
git checkout -b feature/your-feature-name
```

#### Important Notes

- Do not make changes directly on the `main` branch
- Create a new branch derived from `main` for new features
- Submit your pull requests to the `main` branch

---

## Repository Information / Depo Bilgileri

- **Repository**: BurakErguvn/sui (fork of MystenLabs/sui)
- **Current Version / Güncel Sürüm**: 1.65.0
- **Main Branch**: `main`
- **Total Branches / Toplam Branch Sayısı**: 2734

## References / Referanslar

- See [CONTRIBUTING.md](./CONTRIBUTING.md) for contribution guidelines
- See [README.md](./README.md) for project overview
- See [CLAUDE.md](./CLAUDE.md) for development commands and architecture

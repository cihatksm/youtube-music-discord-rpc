Code signing (Windows) — Açıklama ve Kurulum

Neden gerekli?

- Windows, bilinmeyen yayımlayıcıya sahip .exe yükleyicilerini SmartScreen ile engelleyebilir veya "Windows protected your PC" gibi uyarılar gösterebilir.
- Bu uyarılar lisansla (MIT vb.) ilişkili değildir — uygulamanın güvenilir görünmesi için kodun dijital olarak imzalanması gerekir.

Özet

1. Lisans: Projede zaten `LICENSE` (MIT) dosyası ve `package.json` içindeki `license` alanı bulunuyor.
2. SmartScreen/Windows uyarılarını azaltmak için: uygulamayı kod ile imzalamanız gerekir. En hızlı ve en sağlam çözüm EV (Extended Validation) code-signing sertifikasıdır.

Sertifika edinme

- Sertifika sağlayıcıları: DigiCert, Sectigo, GlobalSign, vs.
- EV sertifikası, SmartScreen tarafından ilk yayınlarda daha az uyarı çıkarır (itibar kazanmaya gerek kalmadan daha az uyarı).
- OV/standard kod imzalama sertifikası da işe yarar ama SmartScreen itibar kazanana kadar uyarı olabilir.

Nasıl kullanılır (electron-builder ile)

- electron-builder, otomatik olarak aşağıdaki environment değişkenlerini kullanarak imzalama yapar:
  - `CSC_LINK` - .p12/.pfx dosyasına işaret eden yol veya `base64:` ile başlayan base64 içeriği
  - `CSC_KEY_PASSWORD` - sertifika parolası

- Lokal örnek (Windows PowerShell):

```powershell
$env:CSC_LINK = "C:\path\to\cert.p12"
$env:CSC_KEY_PASSWORD = "s3cret"
npm run build
```

- CI örneği (GitLab CI):
  - `CERT_P12` (masked variable) içine base64 ile şifrelenmiş .p12 içeriğini koyun veya dosyayı güvenli bir yerde saklayın.
  - Job içinde certificate dosyasını oluşturun ve `CSC_LINK` olarak dosya yolunu ayarlayın.

```yaml
build_windows:
  script:
    - echo "$CERT_P12" | base64 -d > cert.p12
    - export CSC_LINK="$CI_PROJECT_DIR/cert.p12"
    - export CSC_KEY_PASSWORD="$CERT_PASSWORD"
    - npm run build
```

- Alternatif: `CSC_LINK` içine doğrudan `base64:` prefiksi ile base64 içeriği verebilirsiniz:

```bash
export CSC_LINK="base64:$(base64 -w0 cert.p12)"
export CSC_KEY_PASSWORD="s3cret"
npm run build
```

electron-builder ayarları

- Mevcut `build.cjs` dosyası `nsis` kullanıyor ve `license: "LICENSE"` olarak ayarlı — bu EULA/License ekranını kurulumda gösterir.
- Kod imzalama bilgilerini doğrudan `build` konfigürasyonuna eklemek isterseniz (yerel kullanım):

```js
win: {
  ...,
  certificateFile: "path/to/cert.p12",
  certificatePassword: "yourPassword"
}
```

(not: bu yöntemle parolayı doğrudan dosyada saklamayın; CI veya geliştirici makineleri için environment değişkenleri tercih edilir.)

Son notlar

- Lisansınız (`LICENSE`) yükleyicide zaten gösterilecek şekilde konfigüre edilmiş.
- Ancak lisans dosyası SmartScreen uyarılarını kaldırmaz — imzalama gereklidir.
- İmzalama için bir sertifika satın almanız, CI ortamınızı ona göre yapılandırmanız ve üretim derlemesini bu sertifika ile imzalamanız gerekir.

Ek ipuçları — Minimum uyarı için en iyi uygulamalar

- EV (Extended Validation) kod imzalama sertifikası kullanın: SmartScreen uyarılarını en hızlı azaltan çözüm EV sertifikasıdır.
- Tutarlı `publisherName`/yayıncı ismi kullanın: aynı yayımlayıcı adı ile imzalanmış uygulamalar zaman içinde itibar kazanır daha hızlı.
- Tüm dağıtılan artefaktları imzalayın: hem setup.exe hem de içindeki exe/installer bileşenleri imzalanmalı.
- Zaman damgası (timestamp) kullanın: imzalama sırasında zaman damgası eklerseniz, sertifika süresi dolduktan sonra bile imza geçerliliğini korur.

GitLab CI örneği (daha ayrıntılı)

1) GitLab CI `Variables` içinde iki gizli değişken oluşturun:
  - `CERT_P12` -> p12 içeriğinin base64 ile encode edilmiş hali (masked, protected)
  - `CERT_PASSWORD` -> p12 parolası (masked, protected)

2) Örnek job (kök `.gitlab-ci.yml` içine veya `ci/` altında kullanabilirsiniz):

```yaml
stages:
  - build

build_windows:
  stage: build
  image: node:16
  script:
    - echo "$CERT_P12" | base64 -d > cert.p12
    - export CSC_LINK="$CI_PROJECT_DIR/cert.p12"
    - export CSC_KEY_PASSWORD="$CERT_PASSWORD"
    - npm ci --prefer-offline --no-audit --progress=false
    - npm run build
  artifacts:
    when: always
    paths:
      - out/
  only:
    - tags
```

Not: Runner makinenizin platformuna göre (Windows runner üzerinde `signtool` kullanmak isterseniz) ayarlar değişebilir; genellikle Linux/macOS CI runner'larında `osslsigncode` ile base64 olarak `CSC_LINK` vererek imzalama yapılır.

Yardım isterseniz CI pipeline örneğini doğrudan repo içine ekleyebilir veya `build.cjs`'e ek açıklamalar/varsayılanlar ekleyebilirim.

İsterseniz:
- `build.cjs` içine bir uyarı/rehber (ben ekledim) ve bu repo içine `SIGNING.md` dosyasını oluşturdum.
- İsterseniz CI için örnek `.gitlab-ci.yml` snippet'i hazırlayabilirim veya `build.cjs`'e `certificateFile`/`certificatePassword` okuma örneği ekleyebilirim.

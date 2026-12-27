# Sharplay

## Derleme (Windows 10/11)

1. https://rustup.rs adresinden Rust'ı kurun (stable, `x86_64-pc-windows-msvc`).
2. Visual Studio Build Tools içinden "Desktop development with C++" bileşenini kurun.
3. Proje klasöründe:

```
rustup update stable
cargo run
cargo build --release
```

Çıktı: `target\release\sharplay.exe` (CRT statik bağlanır, tek dosya).
Veriler exe yanındaki `data\` klasörüne, yazılamıyorsa `%APPDATA%\Sharplay` altına yazılır.
İlk başarılı derlemeden sonra `Cargo.lock` dosyasını saklayın.

## Crate sürümleri

eframe 0.33 (egui), rodio 0.23, lofty 0.22, notify 8, walkdir 2, serde 1, serde_json 1,
crossbeam-channel 0.5, rand 0.9, image 0.25, rfd 0.15, tray-icon 0.21, souvlaki 0.8,
discord-rich-presence 1.1, raw-window-handle 0.6, windows-sys 0.59.

## Neden egui

Anlık modlu yapı; arama, sanal liste, sürükle-bırak ve özel çizilen çalma barı az kodla kuruluyor.
`iced` daha katı bir mimari sunar ama bu boyutta uygulamada daha fazla tesisat ister.

## Modüller

```
main.rs                 pencere
config.rs               ayarlar, veri klasörü
storage.rs              Repository trait + JSON
metadata.rs             etiket ve kapak okuma
library/                tarama, izleme, indeks
playlists.rs            çalma listeleri
audio/                  motor iş parçacığı, sıra, decoder sarmalayıcı
system_integration/     medya tuşları, Discord, tepsi, pencere
ui/                     tema, simgeler, görünümler, çalma barı
i18n.rs                 TR / EN
lyrics.rs               ileride .lrc için arayüz
```

## Ses motorunun sınırları

- Seek: `try_seek` kullanılır. Hassasiyet dosya biçimine ve symphonia çözücüsüne bağlıdır;
  VBR MP3 ve bazı AAC dosyalarında örnek hassasiyeti garanti edilmez.
- Gapless: sıradaki parça son 4 saniyede aynı oynatıcıya eklenir. Yalnızca örnekleme hızı ve
  kanal sayısı aynıysa; farklıysa normal geçiş yapılır. Kodlayıcı boşluk bilgisi olmayan
  dosyalarda küçük bir sessizlik kalabilir.
- Crossfade: rodio'da hazır yok; iki `Player` aynı mixer'da, ses rampasıyla bindirilir.
  Açıkken gapless devre dışı kalır. Parça, geçiş süresinin iki katından kısaysa uygulanmaz.
- Biçimler: MP3, FLAC, WAV, OGG Vorbis, M4A (AAC/ALAC), AAC, AIFF. Opus ve WMA desteklenmez.
- Ses çıkışı aygıtı çalışırken değişirse uygulamayı yeniden başlatmak gerekebilir.

## Discord

discord.com/developers/applications adresinde bir uygulama oluşturup "Application ID" değerini
Ayarlar'a yapıştırın. Discord'da görünen ad, o uygulamanın adıdır.

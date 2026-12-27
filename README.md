# Sharplay

Windows 10/11 için Rust ve `rodio` tabanlı, yerel MP3 arşivlerine odaklı masaüstü müzik oynatıcı.

## İndirme
Hazır Windows sürümü için **Releases** sekmesine bakın.

## Özellikler
- Yerel MP3 arşivi (keşfet, şarkılar, listeler, sanatçı, favoriler, son dinlenenler)
- Oynatma kuyruğu, boşluksuz çalma, yumuşak geçiş ve çapraz geçiş
- Ekolayzır ve ses ayarları
- Sistem tepsisine küçültme ve isteğe bağlı Discord Rich Presence

## Derleme (Windows 10/11)
1. [rustup.rs](https://rustup.rs) üzerinden Rust'ı kurun (`stable`, `x86_64-pc-windows-msvc`).
2. Visual Studio Build Tools içinden "Desktop development with C++" bileşenini kurun.
3. Proje klasöründe:
   ```powershell
   cargo build --release

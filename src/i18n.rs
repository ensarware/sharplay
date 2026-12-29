use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Lang {
    Tr,
    En,
}

impl Lang {
    pub fn strings(self) -> &'static Strings {
        match self {
            Lang::Tr => &TR,
            Lang::En => &EN,
        }
    }
}

macro_rules! strings {
    ($($key:ident: $tr:literal, $en:literal;)*) => {
        pub struct Strings { $(pub $key: &'static str,)* }
        static TR: Strings = Strings { $($key: $tr,)* };
        static EN: Strings = Strings { $($key: $en,)* };
    };
}

strings! {
    home: "Ana Sayfa", "Home";
    library: "Kütüphane", "Library";
    new_playlist: "Çalma Listesi Oluştur", "Create Playlist";
    playlist_name: "Yeni liste", "New playlist";
    dropped: "Bırakılanlar", "Dropped files";
    queue: "Sıra", "Queue";
    queue_empty: "Sırada parça yok. Bir parçaya sağ tıklayıp sıraya ekleyin.", "The queue is empty. Right-click a track to add it.";
    settings: "Ayarlar", "Settings";
    welcome: "Müzik klasörünüzü seçin", "Choose your music folder";
    welcome_hint: "Alt klasörler de taranır. Sonradan başka klasör ekleyebilirsiniz.", "Subfolders are scanned too. You can add more folders later.";
    add_folder: "Klasör ekle", "Add folder";
    remove: "Kaldır", "Remove";
    search: "Şarkı veya sanatçı ara", "Search songs or artists";
    title: "Şarkı", "Title";
    artist: "Sanatçı", "Artist";
    album: "Albüm", "Album";
    year: "Yıl", "Year";
    duration: "Süre", "Duration";
    added: "Eklenme", "Date added";
    unknown_artist: "Bilinmeyen sanatçı", "Unknown artist";
    tracks: "parça", "tracks";
    scanning: "Taranıyor…", "Scanning…";
    nothing_found: "Eşleşen parça yok.", "No matching tracks.";
    recent: "Son eklenenler", "Recently added";
    play: "Çal", "Play";
    add_queue: "Sıraya ekle", "Add to queue";
    add_to_playlist: "Listeye ekle", "Add to playlist";
    move_up: "Yukarı taşı", "Move up";
    move_down: "Aşağı taşı", "Move down";
    delete_playlist: "Listeyi sil", "Delete playlist";
    confirm_delete: "Silmeyi onayla", "Confirm delete";
    drop_hint: "Dosyaları buraya sürükleyin ya da kütüphanede sağ tıklayın.", "Drop files here or right-click tracks in the library.";
    missing: "Dosya bulunamadı", "File not found";
    language: "Dil", "Language";
    gapless: "Boşluksuz çalma", "Gapless playback";
    fade: "Yumuşak geçiş (başlat, duraklat, atla)", "Fade (play, pause, skip)";
    crossfade: "Çapraz geçiş", "Crossfade";
    close_tray: "Kapatınca sistem tepsisine küçült", "Close to system tray";
    minimize_tray: "Simge durumunda tepsiye gizle", "Minimize to system tray";
    discord: "Discord'da dinlediğimi göster", "Show what I play on Discord";
    discord_id: "Discord uygulama kimliği", "Discord application ID";
    tray_show: "Pencereyi göster", "Show window";
    play_pause: "Çal / Duraklat", "Play / Pause";
    previous: "Önceki", "Previous";
    next: "Sonraki", "Next";
    shuffle: "Karıştır", "Shuffle";
    repeat: "Tekrarla", "Repeat";
    mute: "Sesi kapat", "Mute";
    quit: "Çıkış", "Quit";
    browse: "Göz At", "Browse";
    discover: "Keşfet", "Discover";
    songs: "Şarkılar", "Songs";
    lists: "Listeler", "Playlists";
    artists: "Sanatçı", "Artists";
    playlist_group: "Çalma Listesi", "Playlist";
    favorites: "Favoriler", "Favorites";
    played: "Son", "Recent";
    my_music: "Müziğim", "My music";
    all: "Tümü", "All";
    seconds: "sn", "s";
    sound: "Ekolayzır ve Ses", "Equalizer & Sound";
    eq_on: "Ekolayzır açık", "Equalizer on";
    reset: "Sıfırla", "Reset";
    albums: "Albümler", "Albums";
    minutes: "dakika", "minutes";
    preamp: "Ön kazanç", "Preamp";
    normalize: "Ses düzeyini sabitle", "Normalize loudness";
    target: "Hedef seviye", "Target level";
    rescan: "Kütüphaneyi güncelle", "Update library";
    new_count: "yeni", "new";
    changed_count: "güncellendi", "updated";
    removed_count: "kaldırıldı", "removed";
    skip: "Sonra", "Later";
    back: "Geri", "Back";
    forward: "İleri", "Next";
    finish: "Bitir", "Finish";
    hello: "Sharplay'e hoş geldiniz", "Welcome to Sharplay";
    hello_text: "Bilgisayarınızdaki müzikleri çalar. Hesap ya da internet gerekmez.", "Plays the music on your computer. No account or internet needed.";
    tour: "Kendinize göre ayarlayın", "Make it yours";
    tour_text: "Çalma listeleri oluşturun, ekolayzırı ve ses sabitleştiriciyi sol menüden açın.", "Create playlists, and open the equalizer and loudness options from the sidebar.";
    about: "Hakkında", "About";
    about_text: "Bilgisayarınızdaki müzik dosyalarını çalan hafif bir oynatıcı.", "A lightweight player for the music files on your computer.";
    version: "Sürüm", "Version";
    donate: "Bağış", "Donate";
    donate_soon: "Destek seçenekleri henüz eklenmedi.", "Support options have not been added yet.";
}

//! Texts every native runtime shows itself, the per-language tables of
//! runtimes that fill Bern's named placeholders, and the conversion of
//! those placeholders to a platform's positional format specifiers.

use bern_ir::Application;
use bern_protocol::LocalizedText;

/// Strings the native runtimes show themselves, with built-in translations.
/// Every runtime receives all of them. An argument is `%@` in the texts the
/// SwiftUI and Compose runtimes format, which convert it to their own
/// specifier, and a `{name}` placeholder in the texts the GTK, WinUI 3 and
/// Web runtimes fill by name.
pub const FRAMEWORK_TEXTS: &[(&str, &[(&str, &str)])] = &[
    // iOS shows windows other than the primary as sheets, closed with this
    // button, and offers to open the primary window again once it closed.
    (
        "bern.window.done",
        &[
            ("zh-Hans", "完成"),
            ("zh-Hant", "完成"),
            ("en", "Done"),
            ("ja", "完了"),
            ("ko", "완료"),
            ("ru", "Готово"),
            ("de", "Fertig"),
            ("fr", "Terminé"),
            ("es", "Listo"),
            ("pt-BR", "Concluído"),
            ("it", "Fine"),
            ("tr", "Bitti"),
            ("vi", "Xong"),
            ("pl", "Gotowe"),
            ("uk", "Готово"),
            ("id", "Selesai"),
        ],
    ),
    (
        "bern.window.open",
        &[
            ("zh-Hans", "打开“%@”"),
            ("zh-Hant", "打開「%@」"),
            ("en", "Open “%@”"),
            ("ja", "“%@”を開く"),
            ("ko", "‘%@’ 열기"),
            ("ru", "Открыть «%@»"),
            ("de", "„%@“ öffnen"),
            ("fr", "Ouvrir « %@ »"),
            ("es", "Abrir «%@»"),
            ("pt-BR", "Abrir “%@”"),
            ("it", "Apri “%@”"),
            ("tr", "“%@” aç"),
            ("vi", "Mở “%@”"),
            ("pl", "Otwórz „%@”"),
            ("uk", "Відкрити «%@»"),
            ("id", "Buka “%@”"),
        ],
    ),
    (
        "bern.window.close",
        &[
            ("zh-Hans", "关闭"),
            ("zh-Hant", "關閉"),
            ("en", "Close"),
            ("ja", "閉じる"),
            ("ko", "닫기"),
            ("ru", "Закрыть"),
            ("de", "Schließen"),
            ("fr", "Fermer"),
            ("es", "Cerrar"),
            ("pt-BR", "Fechar"),
            ("it", "Chiudi"),
            ("tr", "Kapat"),
            ("vi", "Đóng"),
            ("pl", "Zamknij"),
            ("uk", "Закрити"),
            ("id", "Tutup"),
        ],
    ),
    (
        "bern.window.minimize",
        &[
            ("zh-Hans", "最小化"),
            ("zh-Hant", "最小化"),
            ("en", "Minimize"),
            ("ja", "しまう"),
            ("ko", "최소화"),
            ("ru", "Свернуть"),
            ("de", "Minimieren"),
            ("fr", "Réduire"),
            ("es", "Minimizar"),
            ("pt-BR", "Minimizar"),
            ("it", "Riduci a icona"),
            ("tr", "Küçült"),
            ("vi", "Thu nhỏ"),
            ("pl", "Minimalizuj"),
            ("uk", "Згорнути"),
            ("id", "Minimalkan"),
        ],
    ),
    (
        "bern.window.maximize",
        &[
            ("zh-Hans", "最大化"),
            ("zh-Hant", "最大化"),
            ("en", "Maximize"),
            ("ja", "拡大"),
            ("ko", "최대화"),
            ("ru", "Развернуть"),
            ("de", "Maximieren"),
            ("fr", "Agrandir"),
            ("es", "Maximizar"),
            ("pt-BR", "Maximizar"),
            ("it", "Ingrandisci"),
            ("tr", "Büyüt"),
            ("vi", "Phóng to"),
            ("pl", "Maksymalizuj"),
            ("uk", "Розгорнути"),
            ("id", "Maksimalkan"),
        ],
    ),
    (
        "bern.window.restore",
        &[
            ("zh-Hans", "恢复"),
            ("zh-Hant", "恢復"),
            ("en", "Restore"),
            ("ja", "元のサイズに戻す"),
            ("ko", "복원"),
            ("ru", "Восстановить"),
            ("de", "Wiederherstellen"),
            ("fr", "Restaurer"),
            ("es", "Restaurar"),
            ("pt-BR", "Restaurar"),
            ("it", "Ripristina"),
            ("tr", "Geri yükle"),
            ("vi", "Khôi phục"),
            ("pl", "Przywróć"),
            ("uk", "Відновити"),
            ("id", "Pulihkan"),
        ],
    ),
    (
        "bern.window.switcher",
        &[
            ("zh-Hans", "窗口"),
            ("zh-Hant", "視窗"),
            ("en", "Windows"),
            ("ja", "ウインドウ"),
            ("ko", "창"),
            ("ru", "Окна"),
            ("de", "Fenster"),
            ("fr", "Fenêtres"),
            ("es", "Ventanas"),
            ("pt-BR", "Janelas"),
            ("it", "Finestre"),
            ("tr", "Pencereler"),
            ("vi", "Cửa sổ"),
            ("pl", "Okna"),
            ("uk", "Вікна"),
            ("id", "Jendela"),
        ],
    ),
    (
        "bern.window.reopen",
        &[
            ("zh-Hans", "打开“{title}”"),
            ("zh-Hant", "打開「{title}」"),
            ("en", "Open {title}"),
            ("ja", "「{title}」を開く"),
            ("ko", "{title} 열기"),
            ("ru", "Открыть {title}"),
            ("de", "{title} öffnen"),
            ("fr", "Ouvrir {title}"),
            ("es", "Abrir {title}"),
            ("pt-BR", "Abrir {title}"),
            ("it", "Apri {title}"),
            ("tr", "{title} aç"),
            ("vi", "Mở {title}"),
            ("pl", "Otwórz {title}"),
            ("uk", "Відкрити {title}"),
            ("id", "Buka {title}"),
        ],
    ),
    // The item of the `StatusItem`'s menu that `login_item` adds: whether
    // the system starts the application when the user logs in.
    (
        "bern.app.open_at_login",
        &[
            ("zh-Hans", "登录时启动"),
            ("zh-Hant", "登入時啟動"),
            ("en", "Open at Login"),
            ("ja", "ログイン時に開く"),
            ("ko", "로그인 시 열기"),
            ("ru", "Открывать при входе"),
            ("de", "Beim Anmelden öffnen"),
            ("fr", "Ouvrir à l’ouverture de session"),
            ("es", "Abrir al iniciar sesión"),
            ("pt-BR", "Abrir ao iniciar sessão"),
            ("it", "Apri al login"),
            ("tr", "Oturum açılınca aç"),
            ("vi", "Mở khi đăng nhập"),
            ("pl", "Otwórz przy logowaniu"),
            ("uk", "Відкривати під час входу"),
            ("id", "Buka saat masuk"),
        ],
    ),
    // The last item of the `StatusItem`'s menu.
    (
        "bern.app.quit",
        &[
            ("zh-Hans", "退出"),
            ("zh-Hant", "結束"),
            ("en", "Quit"),
            ("ja", "終了"),
            ("ko", "종료"),
            ("ru", "Завершить"),
            ("de", "Beenden"),
            ("fr", "Quitter"),
            ("es", "Salir"),
            ("pt-BR", "Encerrar"),
            ("it", "Esci"),
            ("tr", "Çık"),
            ("vi", "Thoát"),
            ("pl", "Zakończ"),
            ("uk", "Завершити"),
            ("id", "Keluar"),
        ],
    ),
    // The standard menus of the macOS menu bar that the GPUI runtime builds
    // itself; `{name}` is the application's name.
    (
        "bern.menu.about",
        &[
            ("zh-Hans", "关于“{name}”"),
            ("zh-Hant", "關於「{name}」"),
            ("en", "About {name}"),
            ("ja", "{name}について"),
            ("ko", "{name}에 관하여"),
            ("ru", "О программе «{name}»"),
            ("de", "Über „{name}“"),
            ("fr", "À propos de {name}"),
            ("es", "Acerca de {name}"),
            ("pt-BR", "Sobre o {name}"),
            ("it", "Informazioni su {name}"),
            ("tr", "{name} Hakkında"),
            ("vi", "Giới thiệu về {name}"),
            ("pl", "{name} – informacje"),
            ("uk", "Про «{name}»"),
            ("id", "Tentang {name}"),
        ],
    ),
    (
        "bern.menu.services",
        &[
            ("zh-Hans", "服务"),
            ("zh-Hant", "服務"),
            ("en", "Services"),
            ("ja", "サービス"),
            ("ko", "서비스"),
            ("ru", "Службы"),
            ("de", "Dienste"),
            ("fr", "Services"),
            ("es", "Servicios"),
            ("pt-BR", "Serviços"),
            ("it", "Servizi"),
            ("tr", "Servisler"),
            ("vi", "Dịch vụ"),
            ("pl", "Usługi"),
            ("uk", "Служби"),
            ("id", "Layanan"),
        ],
    ),
    (
        "bern.menu.hide",
        &[
            ("zh-Hans", "隐藏“{name}”"),
            ("zh-Hant", "隱藏「{name}」"),
            ("en", "Hide {name}"),
            ("ja", "{name}を非表示"),
            ("ko", "{name} 가리기"),
            ("ru", "Скрыть «{name}»"),
            ("de", "„{name}“ ausblenden"),
            ("fr", "Masquer {name}"),
            ("es", "Ocultar {name}"),
            ("pt-BR", "Ocultar {name}"),
            ("it", "Nascondi {name}"),
            ("tr", "{name} Uygulamasını Gizle"),
            ("vi", "Ẩn {name}"),
            ("pl", "Ukryj {name}"),
            ("uk", "Сховати «{name}»"),
            ("id", "Sembunyikan {name}"),
        ],
    ),
    (
        "bern.menu.hide_others",
        &[
            ("zh-Hans", "隐藏其他"),
            ("zh-Hant", "隱藏其他"),
            ("en", "Hide Others"),
            ("ja", "ほかを非表示"),
            ("ko", "기타 가리기"),
            ("ru", "Скрыть остальные"),
            ("de", "Andere ausblenden"),
            ("fr", "Masquer les autres"),
            ("es", "Ocultar otros"),
            ("pt-BR", "Ocultar Outros"),
            ("it", "Nascondi altre"),
            ("tr", "Diğerlerini Gizle"),
            ("vi", "Ẩn mục khác"),
            ("pl", "Ukryj pozostałe"),
            ("uk", "Сховати інші"),
            ("id", "Sembunyikan Lainnya"),
        ],
    ),
    (
        "bern.menu.show_all",
        &[
            ("zh-Hans", "全部显示"),
            ("zh-Hant", "顯示全部"),
            ("en", "Show All"),
            ("ja", "すべてを表示"),
            ("ko", "모두 보기"),
            ("ru", "Показать все"),
            ("de", "Alle einblenden"),
            ("fr", "Tout afficher"),
            ("es", "Mostrar todo"),
            ("pt-BR", "Mostrar Tudo"),
            ("it", "Mostra tutte"),
            ("tr", "Tümünü Göster"),
            ("vi", "Hiện tất cả"),
            ("pl", "Pokaż wszystkie"),
            ("uk", "Показати всі"),
            ("id", "Tampilkan Semua"),
        ],
    ),
    (
        "bern.menu.quit",
        &[
            ("zh-Hans", "退出“{name}”"),
            ("zh-Hant", "結束「{name}」"),
            ("en", "Quit {name}"),
            ("ja", "{name}を終了"),
            ("ko", "{name} 종료"),
            ("ru", "Завершить «{name}»"),
            ("de", "{name} beenden"),
            ("fr", "Quitter {name}"),
            ("es", "Salir de {name}"),
            ("pt-BR", "Encerrar {name}"),
            ("it", "Esci da {name}"),
            ("tr", "{name} Uygulamasından Çık"),
            ("vi", "Thoát {name}"),
            ("pl", "Zakończ {name}"),
            ("uk", "Завершити «{name}»"),
            ("id", "Keluar {name}"),
        ],
    ),
    (
        "bern.menu.file",
        &[
            ("zh-Hans", "文件"),
            ("zh-Hant", "檔案"),
            ("en", "File"),
            ("ja", "ファイル"),
            ("ko", "파일"),
            ("ru", "Файл"),
            ("de", "Ablage"),
            ("fr", "Fichier"),
            ("es", "Archivo"),
            ("pt-BR", "Arquivo"),
            ("it", "File"),
            ("tr", "Dosya"),
            ("vi", "Tệp"),
            ("pl", "Plik"),
            ("uk", "Файл"),
            ("id", "File"),
        ],
    ),
    (
        "bern.menu.edit",
        &[
            ("zh-Hans", "编辑"),
            ("zh-Hant", "編輯"),
            ("en", "Edit"),
            ("ja", "編集"),
            ("ko", "편집"),
            ("ru", "Правка"),
            ("de", "Bearbeiten"),
            ("fr", "Édition"),
            ("es", "Edición"),
            ("pt-BR", "Editar"),
            ("it", "Modifica"),
            ("tr", "Düzen"),
            ("vi", "Sửa"),
            ("pl", "Edycja"),
            ("uk", "Редагування"),
            ("id", "Edit"),
        ],
    ),
    (
        "bern.menu.undo",
        &[
            ("zh-Hans", "撤销"),
            ("zh-Hant", "還原"),
            ("en", "Undo"),
            ("ja", "取り消す"),
            ("ko", "실행 취소"),
            ("ru", "Отменить"),
            ("de", "Widerrufen"),
            ("fr", "Annuler"),
            ("es", "Deshacer"),
            ("pt-BR", "Desfazer"),
            ("it", "Annulla"),
            ("tr", "Geri Al"),
            ("vi", "Hoàn tác"),
            ("pl", "Cofnij"),
            ("uk", "Відмінити"),
            ("id", "Urungkan"),
        ],
    ),
    (
        "bern.menu.redo",
        &[
            ("zh-Hans", "重做"),
            ("zh-Hant", "重做"),
            ("en", "Redo"),
            ("ja", "やり直す"),
            ("ko", "실행 복귀"),
            ("ru", "Повторить"),
            ("de", "Wiederholen"),
            ("fr", "Rétablir"),
            ("es", "Rehacer"),
            ("pt-BR", "Refazer"),
            ("it", "Ripeti"),
            ("tr", "Yinele"),
            ("vi", "Làm lại"),
            ("pl", "Przywróć"),
            ("uk", "Повторити"),
            ("id", "Ulangi"),
        ],
    ),
    (
        "bern.menu.cut",
        &[
            ("zh-Hans", "剪切"),
            ("zh-Hant", "剪下"),
            ("en", "Cut"),
            ("ja", "カット"),
            ("ko", "오려두기"),
            ("ru", "Вырезать"),
            ("de", "Ausschneiden"),
            ("fr", "Couper"),
            ("es", "Cortar"),
            ("pt-BR", "Recortar"),
            ("it", "Taglia"),
            ("tr", "Kes"),
            ("vi", "Cắt"),
            ("pl", "Wytnij"),
            ("uk", "Вирізати"),
            ("id", "Potong"),
        ],
    ),
    (
        "bern.menu.copy",
        &[
            ("zh-Hans", "拷贝"),
            ("zh-Hant", "拷貝"),
            ("en", "Copy"),
            ("ja", "コピー"),
            ("ko", "복사하기"),
            ("ru", "Скопировать"),
            ("de", "Kopieren"),
            ("fr", "Copier"),
            ("es", "Copiar"),
            ("pt-BR", "Copiar"),
            ("it", "Copia"),
            ("tr", "Kopyala"),
            ("vi", "Sao chép"),
            ("pl", "Kopiuj"),
            ("uk", "Скопіювати"),
            ("id", "Salin"),
        ],
    ),
    (
        "bern.menu.paste",
        &[
            ("zh-Hans", "粘贴"),
            ("zh-Hant", "貼上"),
            ("en", "Paste"),
            ("ja", "ペースト"),
            ("ko", "붙여넣기"),
            ("ru", "Вставить"),
            ("de", "Einsetzen"),
            ("fr", "Coller"),
            ("es", "Pegar"),
            ("pt-BR", "Colar"),
            ("it", "Incolla"),
            ("tr", "Yapıştır"),
            ("vi", "Dán"),
            ("pl", "Wklej"),
            ("uk", "Вставити"),
            ("id", "Tempel"),
        ],
    ),
    (
        "bern.menu.select_all",
        &[
            ("zh-Hans", "全选"),
            ("zh-Hant", "全選"),
            ("en", "Select All"),
            ("ja", "すべてを選択"),
            ("ko", "전체 선택"),
            ("ru", "Выбрать все"),
            ("de", "Alles auswählen"),
            ("fr", "Tout sélectionner"),
            ("es", "Seleccionar todo"),
            ("pt-BR", "Selecionar Tudo"),
            ("it", "Seleziona tutto"),
            ("tr", "Tümünü Seç"),
            ("vi", "Chọn tất cả"),
            ("pl", "Zaznacz wszystko"),
            ("uk", "Вибрати все"),
            ("id", "Pilih Semua"),
        ],
    ),
    (
        "bern.menu.zoom",
        &[
            ("zh-Hans", "缩放"),
            ("zh-Hant", "縮放"),
            ("en", "Zoom"),
            ("ja", "拡大／縮小"),
            ("ko", "확대/축소"),
            ("ru", "Изменить масштаб"),
            ("de", "Zoomen"),
            ("fr", "Réduire/agrandir"),
            ("es", "Zoom"),
            ("pt-BR", "Zoom"),
            ("it", "Ridimensiona"),
            ("tr", "Büyüt/Küçült"),
            ("vi", "Thu phóng"),
            ("pl", "Powiększ"),
            ("uk", "Масштабувати"),
            ("id", "Zoom"),
        ],
    ),
    (
        "bern.menu.front",
        &[
            ("zh-Hans", "前置全部窗口"),
            ("zh-Hant", "將此程式所有視窗移至最前"),
            ("en", "Bring All to Front"),
            ("ja", "すべてを手前に移動"),
            ("ko", "모두 앞으로 가져오기"),
            ("ru", "Все окна — на передний план"),
            ("de", "Alle nach vorne bringen"),
            ("fr", "Tout ramener au premier plan"),
            ("es", "Traer todo al frente"),
            ("pt-BR", "Trazer Todas para a Frente"),
            ("it", "Porta tutto in primo piano"),
            ("tr", "Tümünü Öne Getir"),
            ("vi", "Đưa tất cả ra trước"),
            ("pl", "Przenieś wszystko na wierzch"),
            ("uk", "Усі вікна на передній план"),
            ("id", "Bawa Semua ke Depan"),
        ],
    ),
    (
        "bern.menu.view",
        &[
            ("zh-Hans", "显示"),
            ("zh-Hant", "顯示方式"),
            ("en", "View"),
            ("ja", "表示"),
            ("ko", "보기"),
            ("ru", "Вид"),
            ("de", "Darstellung"),
            ("fr", "Présentation"),
            ("es", "Visualización"),
            ("pt-BR", "Visualizar"),
            ("it", "Vista"),
            ("tr", "Görüntü"),
            ("vi", "Xem"),
            ("pl", "Widok"),
            ("uk", "Вигляд"),
            ("id", "Tampilan"),
        ],
    ),
    (
        "bern.menu.window",
        &[
            ("zh-Hans", "窗口"),
            ("zh-Hant", "視窗"),
            ("en", "Window"),
            ("ja", "ウインドウ"),
            ("ko", "창"),
            ("ru", "Окно"),
            ("de", "Fenster"),
            ("fr", "Fenêtre"),
            ("es", "Ventana"),
            ("pt-BR", "Janela"),
            ("it", "Finestra"),
            ("tr", "Pencere"),
            ("vi", "Cửa sổ"),
            ("pl", "Okno"),
            ("uk", "Вікно"),
            ("id", "Jendela"),
        ],
    ),
    (
        "bern.menu.help",
        &[
            ("zh-Hans", "帮助"),
            ("zh-Hant", "輔助說明"),
            ("en", "Help"),
            ("ja", "ヘルプ"),
            ("ko", "도움말"),
            ("ru", "Справка"),
            ("de", "Hilfe"),
            ("fr", "Aide"),
            ("es", "Ayuda"),
            ("pt-BR", "Ajuda"),
            ("it", "Aiuto"),
            ("tr", "Yardım"),
            ("vi", "Trợ giúp"),
            ("pl", "Pomoc"),
            ("uk", "Довідка"),
            ("id", "Bantuan"),
        ],
    ),
    (
        "bern.window.settings",
        &[
            ("zh-Hans", "设置"),
            ("zh-Hant", "設定"),
            ("en", "Settings"),
            ("ja", "設定"),
            ("ko", "설정"),
            ("ru", "Настройки"),
            ("de", "Einstellungen"),
            ("fr", "Réglages"),
            ("es", "Ajustes"),
            ("pt-BR", "Configurações"),
            ("it", "Impostazioni"),
            ("tr", "Ayarlar"),
            ("vi", "Cài đặt"),
            ("pl", "Ustawienia"),
            ("uk", "Налаштування"),
            ("id", "Pengaturan"),
        ],
    ),
    (
        "bern.alert.failed",
        &[
            ("zh-Hans", "无法完成操作"),
            ("zh-Hant", "無法完成操作"),
            ("en", "The action couldn’t be completed"),
            ("ja", "操作を完了できませんでした"),
            ("ko", "작업을 완료할 수 없습니다"),
            ("ru", "Не удалось выполнить действие"),
            ("de", "Die Aktion konnte nicht abgeschlossen werden"),
            ("fr", "L’action n’a pas pu être effectuée"),
            ("es", "No se pudo completar la acción"),
            ("pt-BR", "Não foi possível concluir a ação"),
            ("it", "Impossibile completare l’azione"),
            ("tr", "İşlem tamamlanamadı"),
            ("vi", "Không thể hoàn tất thao tác"),
            ("pl", "Nie udało się wykonać działania"),
            ("uk", "Не вдалося виконати дію"),
            ("id", "Tindakan tidak dapat diselesaikan"),
        ],
    ),
    (
        "bern.alert.ok",
        &[
            ("zh-Hans", "好"),
            ("zh-Hant", "好"),
            ("en", "OK"),
            ("ja", "OK"),
            ("ko", "확인"),
            ("ru", "ОК"),
            ("de", "OK"),
            ("fr", "OK"),
            ("es", "Aceptar"),
            ("pt-BR", "OK"),
            ("it", "OK"),
            ("tr", "Tamam"),
            ("vi", "OK"),
            ("pl", "OK"),
            ("uk", "Гаразд"),
            ("id", "OK"),
        ],
    ),
    (
        "bern.startup.failed",
        &[
            ("zh-Hans", "应用未能启动"),
            ("zh-Hant", "App 無法啟動"),
            ("en", "The app couldn’t start"),
            ("ja", "アプリを起動できませんでした"),
            ("ko", "앱을 시작할 수 없습니다"),
            ("ru", "Не удалось запустить приложение"),
            ("de", "Die App konnte nicht gestartet werden"),
            ("fr", "L’application n’a pas pu démarrer"),
            ("es", "No se pudo iniciar la aplicación"),
            ("pt-BR", "Não foi possível iniciar o aplicativo"),
            ("it", "Impossibile avviare l’app"),
            ("tr", "Uygulama başlatılamadı"),
            ("vi", "Không thể khởi động ứng dụng"),
            ("pl", "Nie udało się uruchomić aplikacji"),
            ("uk", "Не вдалося запустити застосунок"),
            ("id", "Aplikasi tidak dapat dimulai"),
        ],
    ),
    (
        "bern.split.more",
        &[
            ("zh-Hans", "更多选项"),
            ("zh-Hant", "更多選項"),
            ("en", "More Options"),
            ("ja", "その他のオプション"),
            ("ko", "추가 옵션"),
            ("ru", "Другие параметры"),
            ("de", "Weitere Optionen"),
            ("fr", "Plus d’options"),
            ("es", "Más opciones"),
            ("pt-BR", "Mais opções"),
            ("it", "Altre opzioni"),
            ("tr", "Diğer seçenekler"),
            ("vi", "Tùy chọn khác"),
            ("pl", "Więcej opcji"),
            ("uk", "Інші параметри"),
            ("id", "Opsi lainnya"),
        ],
    ),
    (
        "bern.query.loading",
        &[
            ("zh-Hans", "正在载入…"),
            ("zh-Hant", "正在載入…"),
            ("en", "Loading…"),
            ("ja", "読み込み中…"),
            ("ko", "불러오는 중…"),
            ("ru", "Загрузка…"),
            ("de", "Wird geladen…"),
            ("fr", "Chargement…"),
            ("es", "Cargando…"),
            ("pt-BR", "Carregando…"),
            ("it", "Caricamento…"),
            ("tr", "Yükleniyor…"),
            ("vi", "Đang tải…"),
            ("pl", "Wczytywanie…"),
            ("uk", "Завантаження…"),
            ("id", "Memuat…"),
        ],
    ),
    (
        "bern.query.failed",
        &[
            ("zh-Hans", "无法载入"),
            ("zh-Hant", "無法載入"),
            ("en", "Couldn’t Load"),
            ("ja", "読み込めませんでした"),
            ("ko", "불러올 수 없음"),
            ("ru", "Не удалось загрузить"),
            ("de", "Laden fehlgeschlagen"),
            ("fr", "Chargement impossible"),
            ("es", "No se pudo cargar"),
            ("pt-BR", "Não foi possível carregar"),
            ("it", "Impossibile caricare"),
            ("tr", "Yüklenemedi"),
            ("vi", "Không thể tải"),
            ("pl", "Nie udało się wczytać"),
            ("uk", "Не вдалося завантажити"),
            ("id", "Tidak dapat memuat"),
        ],
    ),
    (
        "bern.query.retry",
        &[
            ("zh-Hans", "重试"),
            ("zh-Hant", "重試"),
            ("en", "Try Again"),
            ("ja", "再試行"),
            ("ko", "다시 시도"),
            ("ru", "Повторить"),
            ("de", "Erneut versuchen"),
            ("fr", "Réessayer"),
            ("es", "Reintentar"),
            ("pt-BR", "Tentar novamente"),
            ("it", "Riprova"),
            ("tr", "Yeniden dene"),
            ("vi", "Thử lại"),
            ("pl", "Spróbuj ponownie"),
            ("uk", "Спробувати ще раз"),
            ("id", "Coba lagi"),
        ],
    ),
    (
        "bern.media.video",
        &[
            ("zh-Hans", "视频"),
            ("zh-Hant", "影片"),
            ("en", "Video"),
            ("ja", "ビデオ"),
            ("ko", "동영상"),
            ("ru", "Видео"),
            ("de", "Video"),
            ("fr", "Vidéo"),
            ("es", "Vídeo"),
            ("pt-BR", "Vídeo"),
            ("it", "Video"),
            ("tr", "Video"),
            ("vi", "Video"),
            ("pl", "Wideo"),
            ("uk", "Відео"),
            ("id", "Video"),
        ],
    ),
    (
        "bern.media.play",
        &[
            ("zh-Hans", "播放"),
            ("zh-Hant", "播放"),
            ("en", "Play"),
            ("ja", "再生"),
            ("ko", "재생"),
            ("ru", "Воспроизвести"),
            ("de", "Wiedergeben"),
            ("fr", "Lire"),
            ("es", "Reproducir"),
            ("pt-BR", "Reproduzir"),
            ("it", "Riproduci"),
            ("tr", "Oynat"),
            ("vi", "Phát"),
            ("pl", "Odtwórz"),
            ("uk", "Відтворити"),
            ("id", "Putar"),
        ],
    ),
    (
        "bern.media.pause",
        &[
            ("zh-Hans", "暂停"),
            ("zh-Hant", "暫停"),
            ("en", "Pause"),
            ("ja", "一時停止"),
            ("ko", "일시 정지"),
            ("ru", "Пауза"),
            ("de", "Pause"),
            ("fr", "Pause"),
            ("es", "Pausa"),
            ("pt-BR", "Pausar"),
            ("it", "Pausa"),
            ("tr", "Duraklat"),
            ("vi", "Tạm dừng"),
            ("pl", "Pauza"),
            ("uk", "Пауза"),
            ("id", "Jeda"),
        ],
    ),
    (
        "bern.media.like",
        &[
            ("zh-Hans", "收藏"),
            ("zh-Hant", "收藏"),
            ("en", "Favorite"),
            ("ja", "お気に入り"),
            ("ko", "즐겨찾기"),
            ("ru", "В избранное"),
            ("de", "Merken"),
            ("fr", "Favori"),
            ("es", "Favorito"),
            ("pt-BR", "Favoritar"),
            ("it", "Preferito"),
            ("tr", "Favorilere ekle"),
            ("vi", "Yêu thích"),
            ("pl", "Ulubione"),
            ("uk", "В обране"),
            ("id", "Favorit"),
        ],
    ),
    (
        "bern.media.unlike",
        &[
            ("zh-Hans", "取消收藏"),
            ("zh-Hant", "取消收藏"),
            ("en", "Unfavorite"),
            ("ja", "お気に入り解除"),
            ("ko", "즐겨찾기 해제"),
            ("ru", "Убрать из избранного"),
            ("de", "Nicht mehr merken"),
            ("fr", "Retirer des favoris"),
            ("es", "Quitar de favoritos"),
            ("pt-BR", "Desfavoritar"),
            ("it", "Rimuovi dai preferiti"),
            ("tr", "Favorilerden çıkar"),
            ("vi", "Bỏ yêu thích"),
            ("pl", "Usuń z ulubionych"),
            ("uk", "Прибрати з обраного"),
            ("id", "Hapus favorit"),
        ],
    ),
    (
        "bern.media.mute",
        &[
            ("zh-Hans", "静音"),
            ("zh-Hant", "靜音"),
            ("en", "Mute"),
            ("ja", "消音"),
            ("ko", "음소거"),
            ("ru", "Выключить звук"),
            ("de", "Stummschalten"),
            ("fr", "Couper le son"),
            ("es", "Silenciar"),
            ("pt-BR", "Silenciar"),
            ("it", "Disattiva audio"),
            ("tr", "Sesi kapat"),
            ("vi", "Tắt tiếng"),
            ("pl", "Wycisz"),
            ("uk", "Вимкнути звук"),
            ("id", "Bisukan"),
        ],
    ),
    (
        "bern.media.unmute",
        &[
            ("zh-Hans", "取消静音"),
            ("zh-Hant", "取消靜音"),
            ("en", "Unmute"),
            ("ja", "消音を解除"),
            ("ko", "음소거 해제"),
            ("ru", "Включить звук"),
            ("de", "Ton einschalten"),
            ("fr", "Rétablir le son"),
            ("es", "Activar sonido"),
            ("pt-BR", "Ativar som"),
            ("it", "Attiva audio"),
            ("tr", "Sesi aç"),
            ("vi", "Bật tiếng"),
            ("pl", "Włącz dźwięk"),
            ("uk", "Увімкнути звук"),
            ("id", "Aktifkan suara"),
        ],
    ),
    (
        "bern.media.position",
        &[
            ("zh-Hans", "播放位置"),
            ("zh-Hant", "播放位置"),
            ("en", "Playback Position"),
            ("ja", "再生位置"),
            ("ko", "재생 위치"),
            ("ru", "Позиция воспроизведения"),
            ("de", "Wiedergabeposition"),
            ("fr", "Position de lecture"),
            ("es", "Posición de reproducción"),
            ("pt-BR", "Posição de reprodução"),
            ("it", "Posizione di riproduzione"),
            ("tr", "Oynatma konumu"),
            ("vi", "Vị trí phát"),
            ("pl", "Pozycja odtwarzania"),
            ("uk", "Позиція відтворення"),
            ("id", "Posisi pemutaran"),
        ],
    ),
    (
        "bern.media.volume",
        &[
            ("zh-Hans", "音量"),
            ("zh-Hant", "音量"),
            ("en", "Volume"),
            ("ja", "音量"),
            ("ko", "음량"),
            ("ru", "Громкость"),
            ("de", "Lautstärke"),
            ("fr", "Volume"),
            ("es", "Volumen"),
            ("pt-BR", "Volume"),
            ("it", "Volume"),
            ("tr", "Ses düzeyi"),
            ("vi", "Âm lượng"),
            ("pl", "Głośność"),
            ("uk", "Гучність"),
            ("id", "Volume"),
        ],
    ),
    (
        "bern.media.live",
        &[
            ("zh-Hans", "直播"),
            ("zh-Hant", "直播"),
            ("en", "Live"),
            ("ja", "ライブ"),
            ("ko", "실시간"),
            ("ru", "Прямой эфир"),
            ("de", "Live"),
            ("fr", "En direct"),
            ("es", "En directo"),
            ("pt-BR", "Ao vivo"),
            ("it", "In diretta"),
            ("tr", "Canlı"),
            ("vi", "Trực tiếp"),
            ("pl", "Na żywo"),
            ("uk", "Наживо"),
            ("id", "Langsung"),
        ],
    ),
    (
        "bern.media.empty",
        &[
            ("zh-Hans", "没有视频"),
            ("zh-Hant", "沒有影片"),
            ("en", "No Video"),
            ("ja", "ビデオがありません"),
            ("ko", "동영상 없음"),
            ("ru", "Нет видео"),
            ("de", "Kein Video"),
            ("fr", "Aucune vidéo"),
            ("es", "Sin vídeo"),
            ("pt-BR", "Nenhum vídeo"),
            ("it", "Nessun video"),
            ("tr", "Video yok"),
            ("vi", "Không có video"),
            ("pl", "Brak wideo"),
            ("uk", "Немає відео"),
            ("id", "Tidak ada video"),
        ],
    ),
    (
        "bern.media.failed",
        &[
            ("zh-Hans", "无法播放"),
            ("zh-Hant", "無法播放"),
            ("en", "Can’t Play"),
            ("ja", "再生できません"),
            ("ko", "재생할 수 없음"),
            ("ru", "Не удалось воспроизвести"),
            ("de", "Wiedergabe nicht möglich"),
            ("fr", "Lecture impossible"),
            ("es", "No se puede reproducir"),
            ("pt-BR", "Não foi possível reproduzir"),
            ("it", "Impossibile riprodurre"),
            ("tr", "Oynatılamıyor"),
            ("vi", "Không thể phát"),
            ("pl", "Nie można odtworzyć"),
            ("uk", "Не вдалося відтворити"),
            ("id", "Tidak dapat memutar"),
        ],
    ),
    (
        "bern.media.unavailable",
        &[
            ("zh-Hans", "播放器不可用"),
            ("zh-Hant", "播放器無法使用"),
            ("en", "Player Unavailable"),
            ("ja", "プレーヤーを使用できません"),
            ("ko", "플레이어를 사용할 수 없음"),
            ("ru", "Плеер недоступен"),
            ("de", "Player nicht verfügbar"),
            ("fr", "Lecteur indisponible"),
            ("es", "Reproductor no disponible"),
            ("pt-BR", "Reprodutor indisponível"),
            ("it", "Lettore non disponibile"),
            ("tr", "Oynatıcı kullanılamıyor"),
            ("vi", "Trình phát không khả dụng"),
            ("pl", "Odtwarzacz niedostępny"),
            ("uk", "Програвач недоступний"),
            ("id", "Pemutar tidak tersedia"),
        ],
    ),
    (
        "bern.close.save",
        &[
            ("zh-Hans", "存储"),
            ("zh-Hant", "儲存"),
            ("en", "Save"),
            ("ja", "保存"),
            ("ko", "저장"),
            ("ru", "Сохранить"),
            ("de", "Sichern"),
            ("fr", "Enregistrer"),
            ("es", "Guardar"),
            ("pt-BR", "Salvar"),
            ("it", "Salva"),
            ("tr", "Kaydet"),
            ("vi", "Lưu"),
            ("pl", "Zapisz"),
            ("uk", "Зберегти"),
            ("id", "Simpan"),
        ],
    ),
    (
        "bern.close.dont_save",
        &[
            ("zh-Hans", "不存储"),
            ("zh-Hant", "不儲存"),
            ("en", "Don’t Save"),
            ("ja", "保存しない"),
            ("ko", "저장 안 함"),
            ("ru", "Не сохранять"),
            ("de", "Nicht sichern"),
            ("fr", "Ne pas enregistrer"),
            ("es", "No guardar"),
            ("pt-BR", "Não salvar"),
            ("it", "Non salvare"),
            ("tr", "Kaydetme"),
            ("vi", "Không lưu"),
            ("pl", "Nie zapisuj"),
            ("uk", "Не зберігати"),
            ("id", "Jangan simpan"),
        ],
    ),
    (
        "bern.close.discard",
        &[
            ("zh-Hans", "放弃更改"),
            ("zh-Hant", "放棄變更"),
            ("en", "Discard Changes"),
            ("ja", "変更を破棄"),
            ("ko", "변경 사항 버리기"),
            ("ru", "Отменить изменения"),
            ("de", "Änderungen verwerfen"),
            ("fr", "Annuler les modifications"),
            ("es", "Descartar cambios"),
            ("pt-BR", "Descartar alterações"),
            ("it", "Annulla modifiche"),
            ("tr", "Değişiklikleri sil"),
            ("vi", "Hủy thay đổi"),
            ("pl", "Odrzuć zmiany"),
            ("uk", "Відкинути зміни"),
            ("id", "Buang perubahan"),
        ],
    ),
    (
        "bern.close.cancel",
        &[
            ("zh-Hans", "取消"),
            ("zh-Hant", "取消"),
            ("en", "Cancel"),
            ("ja", "キャンセル"),
            ("ko", "취소"),
            ("ru", "Отмена"),
            ("de", "Abbrechen"),
            ("fr", "Annuler"),
            ("es", "Cancelar"),
            ("pt-BR", "Cancelar"),
            ("it", "Annulla"),
            ("tr", "İptal"),
            ("vi", "Hủy"),
            ("pl", "Anuluj"),
            ("uk", "Скасувати"),
            ("id", "Batal"),
        ],
    ),
    (
        "bern.close.save_detail",
        &[
            ("zh-Hans", "如果不存储，你的更改将会丢失。"),
            ("zh-Hant", "如果不儲存，你的變更將會遺失。"),
            ("en", "Your changes will be lost if you don’t save them."),
            ("ja", "保存しないと、変更は失われます。"),
            ("ko", "저장하지 않으면 변경 사항이 사라집니다."),
            ("ru", "Несохранённые изменения будут потеряны."),
            ("de", "Nicht gesicherte Änderungen gehen verloren."),
            ("fr", "Les modifications non enregistrées seront perdues."),
            ("es", "Los cambios se perderán si no los guardas."),
            ("pt-BR", "As alterações serão perdidas se não forem salvas."),
            ("it", "Le modifiche non salvate andranno perse."),
            ("tr", "Kaydetmezseniz değişiklikler kaybolacak."),
            ("vi", "Các thay đổi sẽ bị mất nếu bạn không lưu."),
            ("pl", "Niezapisane zmiany zostaną utracone."),
            ("uk", "Незбережені зміни буде втрачено."),
            ("id", "Perubahan akan hilang jika tidak disimpan."),
        ],
    ),
    (
        "bern.close.discard_detail",
        &[
            ("zh-Hans", "关闭窗口会放弃这些更改。"),
            ("zh-Hant", "關閉視窗會放棄這些變更。"),
            ("en", "Closing the window discards these changes."),
            ("ja", "ウインドウを閉じると、これらの変更は破棄されます。"),
            ("ko", "창을 닫으면 변경 사항이 사라집니다."),
            ("ru", "Закрытие окна отменит эти изменения."),
            (
                "de",
                "Beim Schließen des Fensters werden diese Änderungen verworfen.",
            ),
            ("fr", "Fermer la fenêtre annule ces modifications."),
            ("es", "Al cerrar la ventana se descartan estos cambios."),
            ("pt-BR", "Fechar a janela descarta estas alterações."),
            (
                "it",
                "Chiudendo la finestra, queste modifiche verranno annullate.",
            ),
            ("tr", "Pencere kapatıldığında bu değişiklikler silinir."),
            ("vi", "Đóng cửa sổ sẽ hủy các thay đổi này."),
            ("pl", "Zamknięcie okna odrzuci te zmiany."),
            ("uk", "Закриття вікна скасує ці зміни."),
            ("id", "Menutup jendela akan membuang perubahan ini."),
        ],
    ),
    (
        "bern.navigation.back",
        &[
            ("zh-Hans", "返回"),
            ("zh-Hant", "返回"),
            ("en", "Back"),
            ("ja", "戻る"),
            ("ko", "뒤로"),
            ("ru", "Назад"),
            ("de", "Zurück"),
            ("fr", "Retour"),
            ("es", "Atrás"),
            ("pt-BR", "Voltar"),
            ("it", "Indietro"),
            ("tr", "Geri"),
            ("vi", "Quay lại"),
            ("pl", "Wstecz"),
            ("uk", "Назад"),
            ("id", "Kembali"),
        ],
    ),
    (
        "bern.navigation.sidebar",
        &[
            ("zh-Hans", "边栏"),
            ("zh-Hant", "側邊欄"),
            ("en", "Sidebar"),
            ("ja", "サイドバー"),
            ("ko", "사이드바"),
            ("ru", "Боковая панель"),
            ("de", "Seitenleiste"),
            ("fr", "Barre latérale"),
            ("es", "Barra lateral"),
            ("pt-BR", "Barra lateral"),
            ("it", "Barra laterale"),
            ("tr", "Kenar çubuğu"),
            ("vi", "Thanh bên"),
            ("pl", "Panel boczny"),
            ("uk", "Бічна панель"),
            ("id", "Bilah samping"),
        ],
    ),
    (
        "bern.navigation.hide_sidebar",
        &[
            ("zh-Hans", "隐藏边栏"),
            ("zh-Hant", "隱藏側邊欄"),
            ("en", "Hide Sidebar"),
            ("ja", "サイドバーを非表示"),
            ("ko", "사이드바 숨기기"),
            ("ru", "Скрыть боковую панель"),
            ("de", "Seitenleiste ausblenden"),
            ("fr", "Masquer la barre latérale"),
            ("es", "Ocultar barra lateral"),
            ("pt-BR", "Ocultar barra lateral"),
            ("it", "Nascondi barra laterale"),
            ("tr", "Kenar çubuğunu gizle"),
            ("vi", "Ẩn thanh bên"),
            ("pl", "Ukryj panel boczny"),
            ("uk", "Приховати бічну панель"),
            ("id", "Sembunyikan bilah samping"),
        ],
    ),
    (
        "bern.navigation.show_sidebar",
        &[
            ("zh-Hans", "显示边栏"),
            ("zh-Hant", "顯示側邊欄"),
            ("en", "Show Sidebar"),
            ("ja", "サイドバーを表示"),
            ("ko", "사이드바 표시"),
            ("ru", "Показать боковую панель"),
            ("de", "Seitenleiste einblenden"),
            ("fr", "Afficher la barre latérale"),
            ("es", "Mostrar barra lateral"),
            ("pt-BR", "Mostrar barra lateral"),
            ("it", "Mostra barra laterale"),
            ("tr", "Kenar çubuğunu göster"),
            ("vi", "Hiện thanh bên"),
            ("pl", "Pokaż panel boczny"),
            ("uk", "Показати бічну панель"),
            ("id", "Tampilkan bilah samping"),
        ],
    ),
    (
        "bern.runtime.missing",
        &[
            (
                "zh-Hans",
                "此应用需要 Windows App Runtime 2，这台电脑上还没有。\n\n要现在用浏览器下载微软的安装程序吗？安装完成后请重新打开此应用。",
            ),
            (
                "zh-Hant",
                "此 App 需要 Windows App Runtime 2，這台電腦上還沒有。\n\n要現在以瀏覽器下載 Microsoft 的安裝程式嗎？安裝完成後請重新開啟此 App。",
            ),
            (
                "en",
                "This app needs the Windows App Runtime 2, which this computer doesn’t have yet.\n\nDownload Microsoft’s installer in your browser now? Open the app again once it’s installed.",
            ),
            (
                "ja",
                "このアプリには Windows App Runtime 2 が必要ですが、このコンピューターにはまだありません。\n\nMicrosoft のインストーラーを今すぐブラウザーでダウンロードしますか？インストール後にアプリをもう一度開いてください。",
            ),
            (
                "ko",
                "이 앱에는 Windows App Runtime 2가 필요합니다. 브라우저에서 Microsoft 설치 프로그램을 다운로드하시겠습니까? 설치 후 앱을 다시 열어 주세요.",
            ),
            (
                "ru",
                "Приложению требуется Windows App Runtime 2. Скачать установщик Microsoft в браузере? После установки откройте приложение снова.",
            ),
            (
                "de",
                "Diese App benötigt Windows App Runtime 2. Das Installationsprogramm von Microsoft jetzt im Browser herunterladen? Öffne die App nach der Installation erneut.",
            ),
            (
                "fr",
                "Cette application nécessite Windows App Runtime 2. Télécharger le programme d’installation de Microsoft dans le navigateur ? Rouvrez l’application après l’installation.",
            ),
            (
                "es",
                "Esta aplicación necesita Windows App Runtime 2. ¿Descargar el instalador de Microsoft en el navegador? Vuelve a abrir la aplicación después de instalarlo.",
            ),
            (
                "pt-BR",
                "Este aplicativo precisa do Windows App Runtime 2. Baixar o instalador da Microsoft no navegador? Abra o aplicativo novamente após a instalação.",
            ),
            (
                "it",
                "Questa app richiede Windows App Runtime 2. Scaricare il programma di installazione Microsoft nel browser? Riapri l’app dopo l’installazione.",
            ),
            (
                "tr",
                "Bu uygulama Windows App Runtime 2 gerektirir. Microsoft yükleyicisi tarayıcıda indirilsin mi? Yükledikten sonra uygulamayı yeniden açın.",
            ),
            (
                "vi",
                "Ứng dụng này cần Windows App Runtime 2. Tải trình cài đặt của Microsoft trong trình duyệt? Mở lại ứng dụng sau khi cài đặt.",
            ),
            (
                "pl",
                "Ta aplikacja wymaga Windows App Runtime 2. Pobrać instalator Microsoft w przeglądarce? Po instalacji otwórz aplikację ponownie.",
            ),
            (
                "uk",
                "Цьому застосунку потрібен Windows App Runtime 2. Завантажити інсталятор Microsoft у браузері? Після встановлення знову відкрийте застосунок.",
            ),
            (
                "id",
                "Aplikasi ini memerlukan Windows App Runtime 2. Unduh penginstal Microsoft di browser sekarang? Buka kembali aplikasi setelah selesai menginstal.",
            ),
        ],
    ),
    (
        "bern.search.clear",
        &[
            ("zh-Hans", "清除"),
            ("zh-Hant", "清除"),
            ("en", "Clear"),
            ("ja", "消去"),
            ("ko", "지우기"),
            ("ru", "Очистить"),
            ("de", "Löschen"),
            ("fr", "Effacer"),
            ("es", "Borrar"),
            ("pt-BR", "Limpar"),
            ("it", "Cancella"),
            ("tr", "Temizle"),
            ("vi", "Xóa"),
            ("pl", "Wyczyść"),
            ("uk", "Очистити"),
            ("id", "Hapus"),
        ],
    ),
    (
        "bern.link.lost",
        &[
            ("zh-Hans", "与引擎的连接已断开，正在重新连接…"),
            ("zh-Hant", "與引擎的連線已中斷，正在重新連線…"),
            ("en", "Lost the connection to the engine. Reconnecting…"),
            ("ja", "エンジンとの接続が切れました。再接続しています…"),
            ("ko", "엔진과 연결이 끊겼습니다. 다시 연결하는 중…"),
            ("ru", "Связь с движком потеряна. Повторное подключение…"),
            (
                "de",
                "Verbindung zur Engine verloren. Verbindung wird wiederhergestellt…",
            ),
            ("fr", "Connexion au moteur perdue. Reconnexion…"),
            ("es", "Se perdió la conexión con el motor. Reconectando…"),
            (
                "pt-BR",
                "A conexão com o mecanismo foi perdida. Reconectando…",
            ),
            ("it", "Connessione al motore persa. Riconnessione…"),
            ("tr", "Motor bağlantısı kesildi. Yeniden bağlanılıyor…"),
            ("vi", "Mất kết nối với bộ máy. Đang kết nối lại…"),
            ("pl", "Utracono połączenie z silnikiem. Ponowne łączenie…"),
            ("uk", "Зв’язок із рушієм втрачено. Повторне підключення…"),
            ("id", "Koneksi ke mesin terputus. Menghubungkan kembali…"),
        ],
    ),
    (
        "bern.link.restarted",
        &[
            ("zh-Hans", "引擎已重新启动，页面将重新载入。"),
            ("zh-Hant", "引擎已重新啟動，頁面將重新載入。"),
            ("en", "The engine restarted. Reloading the page."),
            ("ja", "エンジンが再起動しました。ページを再読み込みします。"),
            ("ko", "엔진이 다시 시작되었습니다. 페이지를 새로 고칩니다."),
            ("ru", "Движок перезапущен. Перезагрузка страницы."),
            (
                "de",
                "Die Engine wurde neu gestartet. Die Seite wird neu geladen.",
            ),
            ("fr", "Le moteur a redémarré. Rechargement de la page."),
            ("es", "El motor se reinició. Recargando la página."),
            (
                "pt-BR",
                "O mecanismo foi reiniciado. Recarregando a página.",
            ),
            (
                "it",
                "Il motore è stato riavviato. Ricaricamento della pagina.",
            ),
            ("tr", "Motor yeniden başlatıldı. Sayfa yeniden yükleniyor."),
            ("vi", "Bộ máy đã khởi động lại. Đang tải lại trang."),
            (
                "pl",
                "Silnik został uruchomiony ponownie. Ponowne wczytywanie strony.",
            ),
            ("uk", "Рушій перезапущено. Перезавантаження сторінки."),
            ("id", "Mesin dimulai ulang. Memuat ulang halaman."),
        ],
    ),
    (
        "bern.link.failed",
        &[
            ("zh-Hans", "无法连接到引擎"),
            ("zh-Hant", "無法連線到引擎"),
            ("en", "Can’t Connect to the Engine"),
            ("ja", "エンジンに接続できません"),
            ("ko", "엔진에 연결할 수 없음"),
            ("ru", "Не удалось подключиться к движку"),
            ("de", "Verbindung zur Engine nicht möglich"),
            ("fr", "Connexion au moteur impossible"),
            ("es", "No se puede conectar con el motor"),
            ("pt-BR", "Não foi possível conectar ao mecanismo"),
            ("it", "Impossibile connettersi al motore"),
            ("tr", "Motora bağlanılamıyor"),
            ("vi", "Không thể kết nối với bộ máy"),
            ("pl", "Nie można połączyć się z silnikiem"),
            ("uk", "Не вдалося підключитися до рушія"),
            ("id", "Tidak dapat terhubung ke mesin"),
        ],
    ),
    // How a `ShortcutInput` and a menu write the space bar, and what a
    // `ShortcutInput` shows while it waits for a key and without a shortcut.
    (
        "bern.shortcut.space",
        &[
            ("zh-Hans", "空格"),
            ("zh-Hant", "空白鍵"),
            ("en", "Space"),
            ("ja", "スペース"),
            ("ko", "스페이스"),
            ("ru", "Пробел"),
            ("de", "Leertaste"),
            ("fr", "Espace"),
            ("es", "Espacio"),
            ("pt-BR", "Espaço"),
            ("it", "Spazio"),
            ("tr", "Boşluk"),
            ("vi", "Dấu cách"),
            ("pl", "Spacja"),
            ("uk", "Пробіл"),
            ("id", "Spasi"),
        ],
    ),
    (
        "bern.shortcut.prompt",
        &[
            ("zh-Hans", "按下快捷键…"),
            ("zh-Hant", "按下快速鍵…"),
            ("en", "Press a Shortcut…"),
            ("ja", "ショートカットを押してください…"),
            ("ko", "단축키를 누르세요…"),
            ("ru", "Нажмите сочетание…"),
            ("de", "Kurzbefehl drücken …"),
            ("fr", "Appuyez sur un raccourci…"),
            ("es", "Pulsa un atajo…"),
            ("pt-BR", "Pressione um atalho…"),
            ("it", "Premi una scorciatoia…"),
            ("tr", "Bir kısayola basın…"),
            ("vi", "Nhấn phím tắt…"),
            ("pl", "Naciśnij skrót…"),
            ("uk", "Натисніть сполучення…"),
            ("id", "Tekan pintasan…"),
        ],
    ),
    (
        "bern.language.system",
        &[
            ("zh-Hans", "跟随系统"),
            ("zh-Hant", "跟隨系統"),
            ("en", "Use System Setting"),
            ("ja", "システムに合わせる"),
            ("ko", "시스템 설정 사용"),
            ("ru", "Как в системе"),
            ("de", "Systemeinstellung"),
            ("fr", "Réglage du système"),
            ("es", "Usar el del sistema"),
            ("pt-BR", "Usar o do sistema"),
            ("it", "Usa impostazione di sistema"),
            ("tr", "Sistem ayarını kullan"),
            ("vi", "Theo hệ thống"),
            ("pl", "Jak w systemie"),
            ("uk", "Як у системі"),
            ("id", "Ikuti sistem"),
        ],
    ),
    (
        "bern.shortcut.none",
        &[
            ("zh-Hans", "无"),
            ("zh-Hant", "無"),
            ("en", "None"),
            ("ja", "なし"),
            ("ko", "없음"),
            ("ru", "Нет"),
            ("de", "Keiner"),
            ("fr", "Aucun"),
            ("es", "Ninguno"),
            ("pt-BR", "Nenhum"),
            ("it", "Nessuno"),
            ("tr", "Yok"),
            ("vi", "Không có"),
            ("pl", "Brak"),
            ("uk", "Немає"),
            ("id", "Tidak ada"),
        ],
    ),
];

/// Languages the runtime's own strings are translated into.
pub fn framework_languages() -> Vec<&'static str> {
    FRAMEWORK_TEXTS[0]
        .1
        .iter()
        .map(|(language, _)| *language)
        .collect()
}

/// Convert Bern placeholders to positional format specifiers made by
/// `specifier` from the 1-based position, escaping `%` as `%%`. Texts
/// without parameters are not formatted, so only their braces are
/// unescaped.
pub fn positional(text: &str, params: &[String], specifier: impl Fn(usize) -> String) -> String {
    if params.is_empty() {
        return unescape_braces(text);
    }
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                out.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                out.push('}');
            }
            '{' => {
                let mut name = String::new();
                for next in chars.by_ref() {
                    if next == '}' {
                        break;
                    }
                    name.push(next);
                }
                let position = params.iter().position(|param| *param == name).unwrap_or(0) + 1;
                out.push_str(&specifier(position));
            }
            '%' => out.push_str("%%"),
            c => out.push(c),
        }
    }
    out
}

/// The text in `language`, else in the default language, else any.
pub fn translation<'a>(text: &'a LocalizedText, language: &str, default: &str) -> &'a str {
    text.get(language)
        .or_else(|| text.get(default))
        .or_else(|| text.translations.values().next().map(String::as_str))
        .unwrap_or("")
}

/// A framework text in `language`, else in English.
pub fn framework(translations: &[(&str, &'static str)], language: &str) -> &'static str {
    translations
        .iter()
        .find(|(candidate, _)| *candidate == language)
        .or_else(|| {
            translations
                .iter()
                .find(|(candidate, _)| *candidate == "en")
        })
        .map(|(_, value)| *value)
        .unwrap_or("")
}

/// A text without parameters as it is shown: `{{` and `}}` stand for one
/// brace, and nothing is filled in at run time.
pub fn unescape_braces(text: &str) -> String {
    text.replace("{{", "{").replace("}}", "}")
}

/// `(language, [(key, text)])` for every supported language, for the
/// runtimes that fill Bern's placeholders by name: the declared texts, the
/// application's name as `app.name`, the framework texts, and the weekday
/// and month names, which fall back to English in a language Bern has none
/// for. Texts with parameters keep their format and escapes for the
/// runtime; the others are stored as they are shown.
pub fn tables(app: &Application) -> Vec<(String, Vec<(String, String)>)> {
    let default = &app.languages.default;
    app.languages
        .supported
        .iter()
        .map(|language| {
            let mut table: Vec<(String, String)> = app
                .texts
                .iter()
                .map(|text| {
                    let value = translation(text, language, default);
                    let value = if text.params.is_empty() {
                        unescape_braces(value)
                    } else {
                        value.to_string()
                    };
                    (text.key.clone(), value)
                })
                .collect();
            let name = app
                .app
                .name
                .get(language)
                .or_else(|| app.app.name.get(default))
                .unwrap_or(&app.app.id);
            table.push(("app.name".into(), name.to_string()));
            for (key, translations) in FRAMEWORK_TEXTS {
                table.push(((*key).into(), framework(translations, language).into()));
            }
            for (key, translations) in bern_protocol::format::date_names() {
                let value = translations
                    .iter()
                    .find(|(candidate, _)| candidate == language)
                    .or_else(|| {
                        translations
                            .iter()
                            .find(|(candidate, _)| *candidate == "en")
                    })
                    .map(|(_, value)| value.clone())
                    .unwrap_or_default();
                table.push((key, value));
            }
            (language.clone(), table)
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use bern_ir::{AppInfo, Languages, Theme, ThemeMode, WindowCatalog};
    use bern_protocol::{ProtocolDescriptor, TypeTable};
    use std::path::Path;

    fn text(key: &str, value: &str, params: &[&str]) -> LocalizedText {
        LocalizedText {
            key: key.into(),
            translations: [("en".to_string(), value.to_string())].into(),
            params: params.iter().map(|param| param.to_string()).collect(),
        }
    }

    pub(crate) fn app(texts: Vec<LocalizedText>) -> Application {
        Application {
            ir_version: bern_ir::IR_VERSION,
            app: AppInfo {
                id: "test".into(),
                bundle_id: "test.app".into(),
                name: LocalizedText::default(),
                version: "1".into(),
                icon: None,
                platform_icons: Default::default(),
                dark_icon: None,
                dark_platform_icons: Default::default(),
                titlebar_icon: None,
                dark_titlebar_icon: None,
                alternate_icons: Default::default(),
                publisher: None,
                files_folder: false,
                cleartext_http: false,
                background_audio: false,
                overlays: false,
                photos: false,
                local_network: false,
                opens: Vec::new(),
            },
            languages: Languages {
                supported: vec!["en".into()],
                default: "en".into(),
                strict: true,
            },
            theme: Theme {
                mode: ThemeMode::System,
                brand_seed: None,
                dynamic_color: false,
            },
            protocol: ProtocolDescriptor {
                descriptor_version: 1,
                namespace: "test".into(),
                version: 1,
                types: TypeTable::default(),
                state: vec![],
                commands: vec![],
                events: vec![],
                modules: vec![],
            },
            types: TypeTable::default(),
            sessions: vec![],
            windows: WindowCatalog {
                handle: "Windows".into(),
                primary: "main".into(),
                windows: vec![],
                accent: None,
                palette: None,
                dynamic_color: None,
                appearance: None,
                icon: None,
                font_family: None,
                menu_bar: None,
                status_item: None,
            },
            players: vec![],
            components: vec![],
            texts,
            resources: vec![],
            layouts: None,
            contracts: vec![],
            style: Default::default(),
            native_files: vec![],
        }
    }

    #[test]
    fn every_framework_text_has_every_framework_language_once() {
        let mut languages = framework_languages();
        languages.sort_unstable();
        let mut keys = Vec::new();
        for (key, translations) in FRAMEWORK_TEXTS {
            let mut found: Vec<_> = translations.iter().map(|(language, _)| *language).collect();
            found.sort_unstable();
            assert_eq!(found, languages, "{key}");
            assert!(!keys.contains(key), "{key} is defined twice");
            keys.push(*key);
        }
    }

    // Native hosts pass a diagnostic category as the second argument to
    // bernLog(level, target, message). It can share the translation prefix.
    fn is_log_target(prefix: &str) -> bool {
        let Some(before_comma) = prefix.trim_end().strip_suffix(',') else {
            return false;
        };
        let line = before_comma.rsplit('\n').next().unwrap_or_default();
        line.rsplit_once("bernLog(").is_some_and(|(before, level)| {
            !before.ends_with(|c: char| c.is_alphanumeric() || c == '_')
                && level.trim().parse::<u8>().is_ok()
        })
    }

    #[test]
    fn only_the_log_category_is_exempt_from_translation() {
        assert!(is_log_target("    bernLog(3, "));
        assert!(!is_log_target("bernLog(3, translate("));
        assert!(!is_log_target(r#"bernLog(3, "category", "#));
        assert!(!is_log_target("other_bernLog(3, "));
        assert!(!is_log_target("label(3, "));
    }

    // UIKit uses internal identifiers to dispatch commands and group menu
    // entries. Their titles still need translations, even with the same prefix.
    fn is_menu_identifier(prefix: &str, key: &str) -> bool {
        let line = prefix.lines().next_back().unwrap_or_default().trim();
        (key.starts_with("bern.cmd.") && line == "let commandID =")
            || (key.starts_with("bern.ios.")
                && (line.ends_with("UIMenu.Identifier(")
                    || (line.ends_with("identifier:") && line.contains("inlineGroup("))))
    }

    #[test]
    fn menu_identifiers_are_distinct_from_visible_titles() {
        assert!(is_menu_identifier("let commandID = ", "bern.cmd.settings"));
        assert!(is_menu_identifier(
            "inlineGroup(items, identifier: ",
            "bern.ios.app."
        ));
        assert!(is_menu_identifier(
            "identifier: UIMenu.Identifier(",
            "bern.ios.menu."
        ));
        assert!(!is_menu_identifier(
            "title: BernText.string(",
            "bern.cmd.settings"
        ));
        assert!(!is_menu_identifier("title: ", "bern.ios.settings"));
    }

    /// Every `"bern.…"` key the runtimes and generators show is defined, so
    /// a new runtime text cannot ship without its translations.
    #[test]
    fn every_text_a_runtime_shows_is_defined() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut dirs = vec![crates.join("bern-gtk/src")];
        for backend in ["swiftui", "compose", "gtk", "qt", "winui3", "web"] {
            let backend = crates.join(format!("bern-backend-{backend}"));
            dirs.push(backend.join("src"));
            dirs.push(backend.join("templates"));
        }
        let mut used = Vec::new();
        // Not every backend has templates of its own.
        while let Some(dir) = dirs.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                    continue;
                }
                let Ok(source) = std::fs::read_to_string(&path) else {
                    continue;
                };
                for (start, _) in source.match_indices("\"bern.") {
                    let key: String = source[start + 1..]
                        .chars()
                        .take_while(|c| c.is_ascii_lowercase() || *c == '_' || *c == '.')
                        .collect();
                    let quoted = source[start + 1 + key.len()..].starts_with(['"', '\\']);
                    if quoted
                        && key.matches('.').count() >= 2
                        && !is_log_target(&source[..start])
                        && !is_menu_identifier(&source[..start], &key)
                    {
                        used.push((key, path.clone()));
                    }
                }
            }
        }
        assert!(
            used.len() > FRAMEWORK_TEXTS.len(),
            "the sources were not found"
        );
        let mut defined: Vec<String> = FRAMEWORK_TEXTS
            .iter()
            .map(|(key, _)| (*key).to_string())
            .collect();
        defined.extend(
            bern_protocol::format::date_names()
                .into_iter()
                .map(|(key, _)| key),
        );
        for (key, path) in used {
            // A key ending in `.` is the start of keys the runtime completes
            // as it runs, such as `bern.date.month.` and the month's number.
            let found = match key.strip_suffix('.') {
                Some(_) => defined.iter().any(|defined| defined.starts_with(&key)),
                None => defined.contains(&key),
            };
            assert!(
                found,
                "{} shows `{key}`, which neither FRAMEWORK_TEXTS nor the date names define",
                path.display()
            );
        }
    }

    #[test]
    fn tables_store_texts_without_parameters_as_shown() {
        let app = app(vec![
            text("plain", "Use {{x}} and }}", &[]),
            text("filled", "{n} of {{all}}", &["n"]),
        ]);
        let tables = tables(&app);
        assert_eq!(tables.len(), 1);
        let (language, table) = &tables[0];
        assert_eq!(language, "en");
        let get = |key: &str| {
            table
                .iter()
                .find(|(candidate, _)| candidate == key)
                .map(|(_, value)| value.as_str())
        };
        assert_eq!(get("plain"), Some("Use {x} and }"));
        // The runtime fills the placeholders and resolves the escapes.
        assert_eq!(get("filled"), Some("{n} of {{all}}"));
        // Without a translated name, the application id stands in.
        assert_eq!(get("app.name"), Some("test"));
        assert_eq!(get("bern.media.empty"), Some("No Video"));
        assert_eq!(
            table.len(),
            3 + FRAMEWORK_TEXTS.len() + bern_protocol::format::date_names().len()
        );
    }

    #[test]
    fn positional_specifiers_and_escapes() {
        let params = ["name".to_string(), "count".to_string()];
        assert_eq!(
            positional("{count} for {name}, 100% {{sure}}", &params, |n| format!(
                "%{n}$s"
            )),
            "%2$s for %1$s, 100%% {sure}"
        );
        assert_eq!(
            positional("100% {{sure}}", &[], |_| unreachable!()),
            "100% {sure}"
        );
    }
}

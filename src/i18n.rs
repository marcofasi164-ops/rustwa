//! Tiny translation table for the RustWA interface.
//! Languages: English (default), Italian, French, German, Russian.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    It,
    Fr,
    De,
    Ru,
}

impl Lang {
    pub const ALL: [Lang; 5] = [Lang::En, Lang::It, Lang::Fr, Lang::De, Lang::Ru];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::It => "it",
            Lang::Fr => "fr",
            Lang::De => "de",
            Lang::Ru => "ru",
        }
    }

    pub fn from_code(code: &str) -> Lang {
        match code.trim().to_ascii_lowercase().as_str() {
            "it" => Lang::It,
            "fr" => Lang::Fr,
            "de" => Lang::De,
            "ru" => Lang::Ru,
            _ => Lang::En,
        }
    }

    /// Name of the language in the language itself.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::It => "Italiano",
            Lang::Fr => "Français",
            Lang::De => "Deutsch",
            Lang::Ru => "Русский",
        }
    }

    fn idx(self) -> usize {
        match self {
            Lang::En => 0,
            Lang::It => 1,
            Lang::Fr => 2,
            Lang::De => 3,
            Lang::Ru => 4,
        }
    }
}

/// Table rows: (key, [en, it, fr, de, ru]).
const STRINGS: &[(&str, [&str; 5])] = &[
    // Navigation rail
    ("nav_chats", ["Chats", "Chat", "Discussions", "Chats", "Чаты"]),
    ("nav_unread", ["Unread", "Non letti", "Non lus", "Ungelesen", "Непрочитанные"]),
    ("nav_archived", ["Archived", "Archiviate", "Archivées", "Archiviert", "Архив"]),
    ("nav_status", ["Status", "Stati", "Statuts", "Status", "Статусы"]),
    ("nav_stickers", ["Stickers", "Sticker", "Stickers", "Sticker", "Стикеры"]),
    ("nav_settings", ["Settings", "Impostazioni", "Paramètres", "Einstellungen", "Настройки"]),
    ("nav_theme_light", ["Switch to light theme", "Passa al tema chiaro", "Passer au thème clair", "Zum hellen Design wechseln", "Включить светлую тему"]),
    ("nav_theme_dark", ["Switch to dark theme", "Passa al tema scuro", "Passer au thème sombre", "Zum dunklen Design wechseln", "Включить тёмную тему"]),
    ("nav_profile", ["Profile & settings", "Profilo e impostazioni", "Profil et paramètres", "Profil & Einstellungen", "Профиль и настройки"]),
    // Chat list
    ("chats", ["Chats", "Chat", "Discussions", "Chats", "Чаты"]),
    ("demo_status", ["Demo · local chats only", "Demo · solo chat locali", "Démo · discussions locales uniquement", "Demo · nur lokale Chats", "Демо · только локальные чаты"]),
    ("syncing", ["Syncing chats…", "Sincronizzazione chat…", "Synchronisation des discussions…", "Chats werden synchronisiert…", "Синхронизация чатов…"]),
    ("not_linked", ["Not linked", "Non collegato", "Non connecté", "Nicht verknüpft", "Не привязано"]),
    ("new_chat", ["New chat", "Nuova chat", "Nouvelle discussion", "Neuer Chat", "Новый чат"]),
    ("new_group", ["New group", "Nuovo gruppo", "Nouveau groupe", "Neue Gruppe", "Новая группа"]),
    ("toggle_theme", ["Toggle theme", "Cambia tema", "Changer de thème", "Design wechseln", "Сменить тему"]),
    ("search_placeholder", ["Search or start a new chat", "Cerca o inizia una nuova chat", "Rechercher ou démarrer une discussion", "Suchen oder neuen Chat starten", "Поиск или новый чат"]),
    ("all", ["All", "Tutte", "Toutes", "Alle", "Все"]),
    ("groups", ["Groups", "Gruppi", "Groupes", "Gruppen", "Группы"]),
    ("chats_one", ["1 chat", "1 chat", "1 discussion", "1 Chat", "1 чат"]),
    ("chats_many", ["{n} chats", "{n} chat", "{n} discussions", "{n} Chats", "{n} чатов"]),
    ("no_chats_found", ["No chats found", "Nessuna chat trovata", "Aucune discussion trouvée", "Keine Chats gefunden", "Чаты не найдены"]),
    ("no_chats_found_detail", ["Try a different name, number or message.", "Prova con un altro nome, numero o messaggio.", "Essayez un autre nom, numéro ou message.", "Versuche einen anderen Namen, eine Nummer oder Nachricht.", "Попробуйте другое имя, номер или сообщение."]),
    ("no_chats_yet", ["No chats yet", "Ancora nessuna chat", "Aucune discussion", "Noch keine Chats", "Чатов пока нет"]),
    ("no_chats_yet_detail", ["Start a new chat to send your first message.", "Inizia una nuova chat per inviare il primo messaggio.", "Démarrez une discussion pour envoyer votre premier message.", "Starte einen neuen Chat für deine erste Nachricht.", "Начните новый чат, чтобы отправить первое сообщение."]),
    ("caught_up", ["You are all caught up", "Sei in pari con i messaggi", "Vous êtes à jour", "Du bist auf dem neuesten Stand", "Вы всё прочитали"]),
    ("caught_up_detail", ["New unread messages will show up here.", "I nuovi messaggi non letti appariranno qui.", "Les nouveaux messages non lus apparaîtront ici.", "Neue ungelesene Nachrichten erscheinen hier.", "Новые непрочитанные сообщения появятся здесь."]),
    ("no_archived", ["No archived chats", "Nessuna chat archiviata", "Aucune discussion archivée", "Keine archivierten Chats", "Нет архивных чатов"]),
    ("no_archived_detail", ["Archived chats stay out of your main list.", "Le chat archiviate restano fuori dalla lista principale.", "Les discussions archivées restent hors de la liste principale.", "Archivierte Chats bleiben außerhalb der Hauptliste.", "Архивные чаты не показываются в основном списке."]),
    ("typing", ["typing…", "sta scrivendo…", "en train d'écrire…", "schreibt…", "печатает…"]),
    ("blocked_contact", ["Blocked contact", "Contatto bloccato", "Contact bloqué", "Kontakt blockiert", "Контакт заблокирован"]),
    ("no_messages", ["No messages yet", "Ancora nessun messaggio", "Aucun message", "Noch keine Nachrichten", "Сообщений пока нет"]),
    ("blocked", ["Blocked", "Bloccato", "Bloqué", "Blockiert", "Заблокирован"]),
    ("menu_pin", ["Pin chat", "Fissa chat", "Épingler la discussion", "Chat anheften", "Закрепить чат"]),
    ("menu_unpin", ["Unpin chat", "Non fissare più", "Désépingler la discussion", "Chat lösen", "Открепить чат"]),
    ("menu_archive", ["Archive chat", "Archivia chat", "Archiver la discussion", "Chat archivieren", "Архивировать чат"]),
    ("menu_unarchive", ["Unarchive chat", "Ripristina chat", "Désarchiver la discussion", "Chat wiederherstellen", "Разархивировать чат"]),
    ("menu_mark_read", ["Mark as read", "Segna come letto", "Marquer comme lu", "Als gelesen markieren", "Отметить прочитанным"]),
    ("menu_mark_unread", ["Mark as unread", "Segna come non letto", "Marquer comme non lu", "Als ungelesen markieren", "Отметить непрочитанным"]),
    ("menu_block", ["Block contact", "Blocca contatto", "Bloquer le contact", "Kontakt blockieren", "Заблокировать контакт"]),
    ("menu_unblock", ["Unblock contact", "Sblocca contatto", "Débloquer le contact", "Kontakt entsperren", "Разблокировать контакт"]),
    ("menu_lock", ["Lock chat", "Blocca chat con password", "Verrouiller la discussion", "Chat sperren", "Заблокировать чат"]),
    ("menu_unlock", ["Unlock chat", "Sblocca chat", "Déverrouiller la discussion", "Chat entsperren", "Разблокировать чат"]),
    // Connection labels
    ("conn_starting", ["Starting client", "Avvio client…", "Démarrage du client", "Client wird gestartet", "Запуск клиента"]),
    ("conn_waiting", ["Waiting for scan", "In attesa di scansione", "En attente du scan", "Warte auf Scan", "Ожидание сканирования"]),
    ("conn_connecting", ["Connecting", "Connessione…", "Connexion", "Verbinden", "Подключение"]),
    ("conn_connected", ["Connected", "Connesso", "Connecté", "Verbunden", "Подключено"]),
    ("conn_disconnected", ["Disconnected", "Disconnesso", "Déconnecté", "Getrennt", "Отключено"]),
    ("conn_failed", ["Connection error", "Errore di connessione", "Erreur de connexion", "Verbindungsfehler", "Ошибка подключения"]),
    // Chat view
    ("subtitle_demo", ["Demo conversation · replies are simulated", "Chat demo · risposte simulate", "Discussion démo · réponses simulées", "Demo-Chat · Antworten werden simuliert", "Демо-чат · ответы симулируются"]),
    ("subtitle_e2e", ["End-to-end encrypted", "Crittografata end-to-end", "Chiffrée de bout en bout", "Ende-zu-Ende-verschlüsselt", "Сквозное шифрование"]),
    ("subtitle_group", ["Group · end-to-end encrypted", "Gruppo · crittografia end-to-end", "Groupe · chiffré de bout en bout", "Gruppe · Ende-zu-Ende-verschlüsselt", "Группа · сквозное шифрование"]),
    ("subtitle_online", ["online", "online", "en ligne", "online", "в сети"]),
    ("subtitle_not_connected", ["Not connected · {status}", "Non connesso · {status}", "Non connecté · {status}", "Nicht verbunden · {status}", "Не подключено · {status}"]),
    ("call", ["Voice call", "Chiamata vocale", "Appel vocal", "Sprachanruf", "Голосовой звонок"]),
    ("video_call", ["Video call", "Videochiamata", "Appel vidéo", "Videoanruf", "Видеозвонок"]),
    ("search_chat", ["Search in chat", "Cerca nella chat", "Rechercher dans la discussion", "Im Chat suchen", "Поиск в чате"]),
    ("pin_chat", ["Pin chat", "Fissa chat", "Épingler la discussion", "Chat anheften", "Закрепить чат"]),
    ("unpin_chat", ["Unpin chat", "Non fissare più", "Désépingler la discussion", "Chat lösen", "Открепить чат"]),
    ("search_messages", ["Search messages", "Cerca messaggi", "Rechercher des messages", "Nachrichten suchen", "Поиск сообщений"]),
    ("close_search", ["Close search", "Chiudi ricerca", "Fermer la recherche", "Suche schließen", "Закрыть поиск"]),
    ("pinned_banner", ["Pinned message", "Messaggio fissato", "Message épinglé", "Angeheftete Nachricht", "Закреплённое сообщение"]),
    ("no_pinned", ["Pinned message", "Messaggio fissato", "Message épinglé", "Angeheftete Nachricht", "Закреплённое сообщение"]),
    // Composer
    ("type_message", ["Type a message", "Scrivi un messaggio", "Écrivez un message", "Nachricht schreiben", "Введите сообщение"]),
    ("send_message", ["Send message", "Invia messaggio", "Envoyer le message", "Nachricht senden", "Отправить сообщение"]),
    ("connect_to_send", ["Connect to WhatsApp to send", "Collegati a WhatsApp per inviare", "Connectez-vous à WhatsApp pour envoyer", "Mit WhatsApp verbinden, um zu senden", "Подключитесь к WhatsApp для отправки"]),
    ("type_first", ["Type a message first", "Scrivi prima un messaggio", "Écrivez d'abord un message", "Schreibe zuerst eine Nachricht", "Сначала введите сообщение"]),
    ("editing_message", ["Editing message", "Modifica messaggio", "Modification du message", "Nachricht bearbeiten", "Редактирование сообщения"]),
    ("cancel", ["Cancel", "Annulla", "Annuler", "Abbrechen", "Отмена"]),
    ("send_photos", ["Send photos", "Invia foto", "Envoyer des photos", "Fotos senden", "Отправить фото"]),
    ("send_document", ["Send document", "Invia documento", "Envoyer un document", "Dokument senden", "Отправить документ"]),
    ("saved_stickers", ["Saved stickers", "Sticker salvati", "Stickers enregistrés", "Gespeicherte Sticker", "Сохранённые стикеры"]),
    ("emoji", ["Emoji", "Emoji", "Émojis", "Emoji", "Эмодзи"]),
    ("enter_hint", ["Enter to send · Shift+Enter for a new line", "Invio per inviare · Maiusc+Invio per andare a capo", "Entrée pour envoyer · Maj+Entrée pour une nouvelle ligne", "Enter zum Senden · Umschalt+Enter für neue Zeile", "Enter — отправить · Shift+Enter — новая строка"]),
    ("enter_hint_demo", ["Enter to send · Shift+Enter for a new line · Demo replies are local", "Invio per inviare · Maiusc+Invio per andare a capo · Risposte demo locali", "Entrée pour envoyer · Maj+Entrée pour une nouvelle ligne · Réponses démo locales", "Enter zum Senden · Umschalt+Enter für neue Zeile · Demo-Antworten sind lokal", "Enter — отправить · Shift+Enter — новая строка · Демо-ответы локальные"]),
    // Messages
    ("e2e_pill", ["Messages are end-to-end encrypted", "I messaggi sono crittografati end-to-end", "Les messages sont chiffrés de bout en bout", "Nachrichten sind Ende-zu-Ende-verschlüsselt", "Сообщения защищены сквозным шифрованием"]),
    ("demo_pill", ["Demo conversation · messages stay on this device", "Chat demo · i messaggi restano su questo dispositivo", "Discussion démo · les messages restent sur cet appareil", "Demo-Chat · Nachrichten bleiben auf diesem Gerät", "Демо-чат · сообщения остаются на этом устройстве"]),
    ("start_conv", ["Start the conversation", "Inizia la conversazione", "Démarrez la conversation", "Starte die Unterhaltung", "Начните разговор"]),
    ("start_demo_detail", ["Send a message below. The reply is generated on this computer.", "Invia un messaggio qui sotto. La risposta è generata su questo computer.", "Envoyez un message ci-dessous. La réponse est générée sur cet ordinateur.", "Sende unten eine Nachricht. Die Antwort wird auf diesem Computer erzeugt.", "Отправьте сообщение ниже. Ответ создаётся на этом компьютере."]),
    ("start_group_detail", ["Send a message to this group.", "Invia un messaggio a questo gruppo.", "Envoyez un message à ce groupe.", "Sende eine Nachricht an diese Gruppe.", "Отправьте сообщение в эту группу."]),
    ("start_dm_detail", ["Send a message to start the chat.", "Invia un messaggio per iniziare la chat.", "Envoyez un message pour démarrer la discussion.", "Sende eine Nachricht, um den Chat zu starten.", "Отправьте сообщение, чтобы начать чат."]),
    ("no_match", ["No matching messages", "Nessun messaggio trovato", "Aucun message correspondant", "Keine passenden Nachrichten", "Сообщения не найдены"]),
    ("no_match_detail", ["Try a different word or close the search.", "Prova un'altra parola o chiudi la ricerca.", "Essayez un autre mot ou fermez la recherche.", "Versuche ein anderes Wort oder schließe die Suche.", "Попробуйте другое слово или закройте поиск."]),
    ("reply_to", ["Reply to {name}", "Rispondi a {name}", "Répondre à {name}", "Antwort an {name}", "Ответ {name}"]),
    ("you", ["You", "Tu", "Vous", "Du", "Вы"]),
    ("today", ["Today", "Oggi", "Aujourd'hui", "Heute", "Сегодня"]),
    ("yesterday", ["Yesterday", "Ieri", "Hier", "Gestern", "Вчера"]),
    // Calls
    ("incoming_call", ["Incoming call", "Chiamata in arrivo", "Appel entrant", "Eingehender Anruf", "Входящий звонок"]),
    ("voice_call", ["Voice call", "Chiamata vocale", "Appel vocal", "Sprachanruf", "Голосовой звонок"]),
    ("accept", ["Accept", "Accetta", "Accepter", "Annehmen", "Принять"]),
    ("reject", ["Reject", "Rifiuta", "Refuser", "Ablehnen", "Отклонить"]),
    ("call_in_progress", ["Call in progress", "Chiamata in corso", "Appel en cours", "Anruf läuft", "Идёт звонок"]),
    ("no_remote_video", ["No remote video", "Nessun video remoto", "Aucune vidéo distante", "Kein entferntes Video", "Нет удалённого видео"]),
    ("hang_up", ["Hang up", "Chiudi", "Raccrocher", "Auflegen", "Завершить"]),
    ("missed_call", ["Missed call", "Chiamata persa", "Appel manqué", "Verpasster Anruf", "Пропущенный звонок"]),
    ("call_log_missed", ["Missed call", "Chiamata persa", "Appel manqué", "Verpasster Anruf", "Пропущенный звонок"]),
    // Message actions
    ("msg_reply", ["Reply", "Rispondi", "Répondre", "Antworten", "Ответить"]),
    ("msg_copy", ["Copy text", "Copia testo", "Copier le texte", "Text kopieren", "Копировать текст"]),
    ("msg_edit", ["Edit", "Modifica", "Modifier", "Bearbeiten", "Изменить"]),
    ("msg_delete_me", ["Delete for me", "Elimina per me", "Supprimer pour moi", "Für mich löschen", "Удалить у меня"]),
    ("msg_delete_all", ["Delete for everyone", "Elimina per tutti", "Supprimer pour tous", "Für alle löschen", "Удалить у всех"]),
    ("msg_pin", ["Pin message", "Fissa messaggio", "Épingler le message", "Nachricht anheften", "Закрепить сообщение"]),
    ("msg_unpin", ["Unpin message", "Non fissare più", "Désépingler le message", "Nachricht lösen", "Открепить сообщение"]),
    ("msg_pin_failed", ["Could not pin the message", "Impossibile fissare il messaggio", "Impossible d'épingler le message", "Nachricht konnte nicht angeheftet werden", "Не удалось закрепить сообщение"]),
    // Settings
    ("settings", ["Settings", "Impostazioni", "Paramètres", "Einstellungen", "Настройки"]),
    ("appearance", ["Appearance", "Aspetto", "Apparence", "Darstellung", "Внешний вид"]),
    ("light", ["Light", "Chiaro", "Clair", "Hell", "Светлая"]),
    ("dark", ["Dark", "Scuro", "Sombre", "Dunkel", "Тёмная"]),
    ("dark_on", ["Dark theme is on", "Tema scuro attivo", "Thème sombre activé", "Dunkles Design ist an", "Тёмная тема включена"]),
    ("light_on", ["Light theme is on", "Tema chiaro attivo", "Thème clair activé", "Helles Design ist an", "Светлая тема включена"]),
    ("accent_color", ["Accent color", "Colore principale", "Couleur d'accent", "Akzentfarbe", "Акцентный цвет"]),
    ("language", ["Language", "Lingua", "Langue", "Sprache", "Язык"]),
    ("account", ["Account", "Account", "Compte", "Konto", "Аккаунт"]),
    ("demo_mode", ["Demo mode · local only", "Modalità demo · solo locale", "Mode démo · local uniquement", "Demo-Modus · nur lokal", "Демо-режим · только локально"]),
    ("linked_number", ["Linked number: {number}", "Numero collegato: {number}", "Numéro connecté : {number}", "Verknüpfte Nummer: {number}", "Привязанный номер: {number}"]),
    ("paired_device", ["Paired device", "Dispositivo accoppiato", "Appareil associé", "Gekoppeltes Gerät", "Связанное устройство"]),
    ("demo_note", ["Demo conversations stay on this computer. Link a device to message real contacts.", "Le chat demo restano su questo computer. Collega un dispositivo per scrivere ai contatti reali.", "Les discussions démo restent sur cet ordinateur. Connectez un appareil pour écrire à de vrais contacts.", "Demo-Chats bleiben auf diesem Computer. Verknüpfe ein Gerät, um echte Kontakte anzuschreiben.", "Демо-чаты остаются на этом компьютере. Привяжите устройство, чтобы писать реальным контактам."]),
    ("app_lock", ["App lock", "Blocco app", "Verrouillage de l'application", "App-Sperre", "Блокировка приложения"]),
    ("app_lock_note", ["Ask for a password when RustWA starts. Locked chats stay hidden until you unlock them.", "Chiedi una password all'avvio di RustWA. Le chat col lucchetto restano nascoste finché non le sblocchi.", "Demander un mot de passe au démarrage de RustWA. Les discussions verrouillées restent cachées jusqu'à leur déverrouillage.", "Beim Start von RustWA ein Passwort verlangen. Gesperrte Chats bleiben verborgen, bis du sie entsperrst.", "Запрашивать пароль при запуске RustWA. Заблокированные чаты скрыты, пока вы их не откроете."]),
    ("set_password", ["Set password", "Imposta password", "Définir un mot de passe", "Passwort festlegen", "Задать пароль"]),
    ("change_password", ["Change password", "Cambia password", "Changer le mot de passe", "Passwort ändern", "Сменить пароль"]),
    ("remove_password", ["Remove password", "Rimuovi password", "Supprimer le mot de passe", "Passwort entfernen", "Удалить пароль"]),
    ("password", ["Password", "Password", "Mot de passe", "Passwort", "Пароль"]),
    ("confirm_password", ["Confirm password", "Conferma password", "Confirmer le mot de passe", "Passwort bestätigen", "Подтвердите пароль"]),
    ("current_password", ["Current password", "Password attuale", "Mot de passe actuel", "Aktuelles Passwort", "Текущий пароль"]),
    ("new_password", ["New password", "Nuova password", "Nouveau mot de passe", "Neues Passwort", "Новый пароль"]),
    ("password_set", ["Password saved", "Password salvata", "Mot de passe enregistré", "Passwort gespeichert", "Пароль сохранён"]),
    ("password_removed", ["Password removed", "Password rimossa", "Mot de passe supprimé", "Passwort entfernt", "Пароль удалён"]),
    ("password_mismatch", ["The passwords do not match", "Le password non coincidono", "Les mots de passe ne correspondent pas", "Die Passwörter stimmen nicht überein", "Пароли не совпадают"]),
    ("password_short", ["Use at least 4 characters", "Usa almeno 4 caratteri", "Utilisez au moins 4 caractères", "Mindestens 4 Zeichen verwenden", "Используйте не менее 4 символов"]),
    ("wrong_password", ["Wrong password", "Password sbagliata", "Mot de passe incorrect", "Falsches Passwort", "Неверный пароль"]),
    ("locked_title", ["RustWA is locked", "RustWA è bloccata", "RustWA est verrouillée", "RustWA ist gesperrt", "RustWA заблокирована"]),
    ("locked_hint", ["Enter your password to open WhatsApp.", "Inserisci la password per aprire WhatsApp.", "Saisissez votre mot de passe pour ouvrir WhatsApp.", "Gib dein Passwort ein, um WhatsApp zu öffnen.", "Введите пароль, чтобы открыть WhatsApp."]),
    ("unlock", ["Unlock", "Sblocca", "Déverrouiller", "Entsperren", "Открыть"]),
    ("locked_chats", ["Locked chats", "Chat col lucchetto", "Discussions verrouillées", "Gesperrte Chats", "Заблокированные чаты"]),
    ("locked_chats_hint", ["These chats are hidden. Enter your password to show them.", "Queste chat sono nascoste. Inserisci la password per mostrarle.", "Ces discussions sont cachées. Saisissez votre mot de passe pour les afficher.", "Diese Chats sind verborgen. Gib dein Passwort ein, um sie anzuzeigen.", "Эти чаты скрыты. Введите пароль, чтобы показать их."]),
    ("unlock_chats", ["Show locked chats", "Mostra chat bloccate", "Afficher les discussions verrouillées", "Gesperrte Chats anzeigen", "Показать заблокированные чаты"]),
    ("hide_chats", ["Hide again", "Nascondi di nuovo", "Masquer à nouveau", "Wieder ausblenden", "Скрыть снова"]),
    ("locked_chat", ["Locked chat", "Chat bloccata", "Discussion verrouillée", "Gesperrter Chat", "Заблокированный чат"]),
    ("chat_locked_toast", ["Chat locked and hidden", "Chat bloccata e nascosta", "Discussion verrouillée et masquée", "Chat gesperrt und verborgen", "Чат заблокирован и скрыт"]),
    ("chat_unlocked_toast", ["Chat unlocked", "Chat sbloccata", "Discussion déverrouillée", "Chat entsperrt", "Чат разблокирован"]),
    ("notification_sound", ["Notification sound", "Suono di notifica", "Son de notification", "Benachrichtigungston", "Звук уведомления"]),
    ("system_beep", ["System default beep", "Suono di sistema predefinito", "Bip système par défaut", "Standard-Systemton", "Системный звук по умолчанию"]),
    ("choose_sound", ["Choose sound file", "Scegli file audio", "Choisir un fichier audio", "Tondatei wählen", "Выбрать звуковой файл"]),
    ("reset_default", ["Reset to default", "Ripristina predefinito", "Réinitialiser", "Auf Standard zurücksetzen", "Сбросить"]),
    ("storage", ["Storage", "Archiviazione", "Stockage", "Speicher", "Хранилище"]),
    ("about", ["About", "Informazioni", "À propos", "Über", "О программе"]),
    ("about_version", ["RustWA {version} · Native Rust desktop client", "RustWA {version} · Client desktop nativo in Rust", "RustWA {version} · Client de bureau natif en Rust", "RustWA {version} · Nativer Rust-Desktop-Client", "RustWA {version} · Нативный клиент для ПК на Rust"]),
    ("unofficial", ["Unofficial client for WhatsApp Web. Not affiliated with WhatsApp or Meta.", "Client non ufficiale per WhatsApp Web. Non affiliato a WhatsApp o Meta.", "Client non officiel pour WhatsApp Web. Sans affiliation avec WhatsApp ou Meta.", "Inoffizieller Client für WhatsApp Web. Nicht mit WhatsApp oder Meta verbunden.", "Неофициальный клиент WhatsApp Web. Не связан с WhatsApp или Meta."]),
    ("back_welcome", ["Back to welcome", "Torna alla schermata iniziale", "Retour à l'accueil", "Zurück zum Start", "На главный экран"]),
    ("unlink_device", ["Unlink this device", "Scollega questo dispositivo", "Dissocier cet appareil", "Dieses Gerät trennen", "Отвязать это устройство"]),
    ("auto_update", ["Automatic updates", "Aggiornamenti automatici", "Mises à jour automatiques", "Automatische Updates", "Автообновление"]),
    ("auto_update_note", ["Check GitHub for new versions at start.", "Controlla nuove versioni su GitHub all'avvio.", "Vérifier les nouvelles versions sur GitHub au démarrage.", "Beim Start auf GitHub nach neuen Versionen suchen.", "Проверять новые версии на GitHub при запуске."]),
    ("check_updates", ["Check for updates", "Controlla aggiornamenti", "Rechercher des mises à jour", "Nach Updates suchen", "Проверить обновления"]),
    ("update_available", ["Update available: v{version}", "Aggiornamento disponibile: v{version}", "Mise à jour disponible : v{version}", "Update verfügbar: v{version}", "Доступно обновление: v{version}"]),
    ("update_download", ["Download update", "Scarica aggiornamento", "Télécharger la mise à jour", "Update herunterladen", "Скачать обновление"]),
    ("update_downloading", ["Downloading update…", "Scarico l'aggiornamento…", "Téléchargement de la mise à jour…", "Update wird heruntergeladen…", "Загрузка обновления…"]),
    ("update_restart", ["Restart to update", "Riavvia per aggiornare", "Redémarrer pour mettre à jour", "Neu starten zum Aktualisieren", "Перезапустить и обновить"]),
    ("update_ready", ["Update downloaded. It will be installed when RustWA restarts.", "Aggiornamento scaricato. Verrà installato al riavvio di RustWA.", "Mise à jour téléchargée. Elle sera installée au redémarrage de RustWA.", "Update heruntergeladen. Es wird beim Neustart von RustWA installiert.", "Обновление загружено. Оно установится при перезапуске RustWA."]),
    ("update_linux_ready", ["Update package downloaded: {path}. Install it with: sudo dpkg -i \"{path}\"", "Pacchetto di aggiornamento scaricato: {path}. Installalo con: sudo dpkg -i \"{path}\"", "Paquet de mise à jour téléchargé : {path}. Installez-le avec : sudo dpkg -i \"{path}\"", "Update-Paket heruntergeladen: {path}. Installiere es mit: sudo dpkg -i \"{path}\"", "Пакет обновления загружен: {path}. Установите его командой: sudo dpkg -i \"{path}\""]),
    ("updated_to", ["RustWA was updated to version {version}", "RustWA è stato aggiornato alla versione {version}", "RustWA a été mis à jour vers la version {version}", "RustWA wurde auf Version {version} aktualisiert", "RustWA обновлён до версии {version}"]),
    ("update_error", ["Update check failed", "Controllo aggiornamenti non riuscito", "Échec de la recherche de mises à jour", "Update-Prüfung fehlgeschlagen", "Ошибка проверки обновлений"]),
    ("update_install_failed", ["Could not install the update. Restart RustWA and try again.", "Impossibile installare l'aggiornamento. Riavvia RustWA e riprova.", "Impossible d'installer la mise à jour. Redémarrez RustWA et réessayez.", "Update konnte nicht installiert werden. Starte RustWA neu und versuche es erneut.", "Не удалось установить обновление. Перезапустите RustWA и попробуйте снова."]),
    ("update_latest", ["RustWA is up to date", "RustWA è aggiornato", "RustWA est à jour", "RustWA ist aktuell", "Установлена последняя версия RustWA"]),
    ("dismiss", ["Dismiss", "Chiudi", "Fermer", "Schließen", "Закрыть"]),
    // Dialogs
    ("new_chat_title", ["New chat", "Nuova chat", "Nouvelle discussion", "Neuer Chat", "Новый чат"]),
    ("name", ["Name", "Nome", "Nom", "Name", "Имя"]),
    ("phone_number", ["Phone number", "Numero di telefono", "Numéro de téléphone", "Telefonnummer", "Номер телефона"]),
    ("start_chat", ["Start chat", "Inizia chat", "Démarrer la discussion", "Chat starten", "Начать чат"]),
    ("create_group_instead", ["Create a group instead", "Crea invece un gruppo", "Créer plutôt un groupe", "Stattdessen Gruppe erstellen", "Вместо этого создать группу"]),
    ("new_group_title", ["New group", "Nuovo gruppo", "Nouveau groupe", "Neue Gruppe", "Новая группа"]),
    ("group_name", ["Group name", "Nome gruppo", "Nom du groupe", "Gruppenname", "Название группы"]),
    ("members", ["Members (phone numbers, one per line or comma separated)", "Membri (numeri di telefono, uno per riga o separati da virgola)", "Membres (numéros de téléphone, un par ligne ou séparés par des virgules)", "Mitglieder (Telefonnummern, eine pro Zeile oder durch Komma getrennt)", "Участники (номера телефонов, по одному в строке или через запятую)"]),
    ("create_group", ["Create group", "Crea gruppo", "Créer le groupe", "Gruppe erstellen", "Создать группу"]),
    ("creating_group", ["Creating group…", "Creazione gruppo…", "Création du groupe…", "Gruppe wird erstellt…", "Создание группы…"]),
    ("profile", ["Profile", "Profilo", "Profil", "Profil", "Профиль"]),
    ("actions", ["Actions", "Azioni", "Actions", "Aktionen", "Действия"]),
    ("group", ["Group", "Gruppo", "Groupe", "Gruppe", "Группа"]),
    ("mute", ["Mute", "Silenzia", "Mettre en sourdine", "Stumm", "Без звука"]),
    ("unmute", ["Unmute", "Riattiva audio", "Activer le son", "Ton an", "Включить звук"]),
    ("blocked_note", ["This contact is blocked.", "Questo contatto è bloccato.", "Ce contact est bloqué.", "Dieser Kontakt ist blockiert.", "Этот контакт заблокирован."]),
    ("block_group_note", ["Blocking is available for contacts only.", "Il blocco è disponibile solo per i contatti.", "Le blocage n'est disponible que pour les contacts.", "Blockieren ist nur für Kontakte verfügbar.", "Блокировка доступна только для контактов."]),
    ("close", ["Close", "Chiudi", "Fermer", "Schließen", "Закрыть"]),
    ("ok", ["OK", "OK", "OK", "OK", "ОК"]),
    // Onboarding
    ("welcome_title", ["Fast, private\nmessaging.", "Messaggi veloci\ne privati.", "Messagerie rapide\net privée.", "Schnelles, privates\nNachrichten.", "Быстрые и приватные\nсообщения."]),
    ("welcome_body", ["A native desktop client for WhatsApp, written in Rust. Light on memory, quick to start, and made for Windows and Linux.", "Un client desktop nativo per WhatsApp, scritto in Rust. Leggero in memoria, veloce ad avviarsi, per Windows e Linux.", "Un client de bureau natif pour WhatsApp, écrit en Rust. Léger en mémoire, rapide au démarrage, pour Windows et Linux.", "Ein nativer Desktop-Client für WhatsApp, geschrieben in Rust. Speicherschonend, schnell gestartet, für Windows und Linux.", "Нативный клиент WhatsApp для ПК, написанный на Rust. Лёгкий, быстрый, для Windows и Linux."]),
    ("welcome_link_title", ["Link your WhatsApp account", "Collega il tuo account WhatsApp", "Associez votre compte WhatsApp", "WhatsApp-Konto verknüpfen", "Привяжите аккаунт WhatsApp"]),
    ("welcome_link_sub", ["Send and receive messages from this computer.", "Invia e ricevi messaggi da questo computer.", "Envoyez et recevez des messages depuis cet ordinateur.", "Nachrichten von diesem Computer senden und empfangen.", "Отправляйте и получайте сообщения с этого компьютера."]),
    ("link_device", ["Link a device", "Collega un dispositivo", "Associer un appareil", "Gerät verknüpfen", "Привязать устройство"]),
    ("explore_demo", ["Explore the demo", "Prova la demo", "Découvrir la démo", "Demo ansehen", "Открыть демо"]),
    ("feat_e2e_title", ["End-to-end encrypted", "Crittografia end-to-end", "Chiffré de bout en bout", "Ende-zu-Ende-verschlüsselt", "Сквозное шифрование"]),
    ("feat_e2e_detail", ["Messages are encrypted by the WhatsApp protocol.", "I messaggi sono crittografati dal protocollo WhatsApp.", "Les messages sont chiffrés par le protocole WhatsApp.", "Nachrichten werden durch das WhatsApp-Protokoll verschlüsselt.", "Сообщения шифруются протоколом WhatsApp."]),
    ("feat_speed_title", ["Native speed", "Velocità nativa", "Rapidité native", "Native Geschwindigkeit", "Нативная скорость"]),
    ("feat_speed_detail", ["A compiled Rust interface with no browser runtime.", "Interfaccia Rust compilata senza browser.", "Une interface Rust compilée sans navigateur.", "Kompilierte Rust-Oberfläche ohne Browser.", "Скомпилированный интерфейс на Rust без браузера."]),
    ("feat_local_title", ["Your data stays local", "I tuoi dati restano locali", "Vos données restent locales", "Deine Daten bleiben lokal", "Ваши данные остаются локально"]),
    ("feat_local_detail", ["Chat history is stored in a local SQLite database.", "La cronologia è salvata in un database SQLite locale.", "L'historique est stocké dans une base SQLite locale.", "Der Chatverlauf wird in einer lokalen SQLite-Datenbank gespeichert.", "История хранится в локальной базе SQLite."]),
    ("welcome_footer", ["Unofficial client · Not affiliated with WhatsApp or Meta", "Client non ufficiale · Non affiliato a WhatsApp o Meta", "Client non officiel · Sans affiliation avec WhatsApp ou Meta", "Inoffizieller Client · Nicht mit WhatsApp oder Meta verbunden", "Неофициальный клиент · Не связан с WhatsApp или Meta"]),
    ("demo_note_onboarding", ["The demo runs locally and does not connect to WhatsApp.", "La demo è locale e non si collega a WhatsApp.", "La démo est locale et ne se connecte pas à WhatsApp.", "Die Demo läuft lokal und verbindet nicht zu WhatsApp.", "Демо работает локально и не подключается к WhatsApp."]),
    // Misc
    ("connected_toast", ["Connected to WhatsApp", "Connesso a WhatsApp", "Connecté à WhatsApp", "Mit WhatsApp verbunden", "Подключено к WhatsApp"]),
    ("downloading_media", ["Downloading media…", "Scarico il file…", "Téléchargement du média…", "Medien werden geladen…", "Загрузка медиа…"]),
    ("copied", ["Message copied to clipboard", "Messaggio copiato", "Message copié", "Nachricht kopiert", "Сообщение скопировано"]),
];

pub fn t(lang: Lang, key: &str) -> &'static str {
    let idx = lang.idx();
    for (k, values) in STRINGS {
        if *k == key {
            return values[idx];
        }
    }
    // Unknown key: return the key itself so missing text is obvious in development.
    Box::leak(key.to_string().into_boxed_str())
}

/// Return a translated string with `{name}` placeholders replaced.
pub fn tf(lang: Lang, key: &str, args: &[(&str, &str)]) -> String {
    let mut out = t(lang, key).to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_every_key() {
        for (key, values) in STRINGS {
            for (i, value) in values.iter().enumerate() {
                assert!(!value.trim().is_empty(), "empty translation for {key} at language {i}");
            }
            assert_eq!(values[0], values[0].trim(), "english key {key} has extra spaces");
        }
        assert_eq!(t(Lang::It, "settings"), "Impostazioni");
        assert_eq!(t(Lang::Ru, "call"), "Голосовой звонок");
        assert_eq!(tf(Lang::De, "update_available", &[("version", "1.2.3")]), "Update verfügbar: v1.2.3");
    }
}

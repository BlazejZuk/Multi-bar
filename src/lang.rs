//! Port of src/lang.cpp
// The languages of RustyBar. The program is written in English and that is also the key: tr() looks an English text up here,
// and what is not in the table stays English. Never translate what is saved, compared or logged. test/texts.py finds what is missing.
use crate::common::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};
use std::sync::OnceLock;
use windows::Win32::Globalization::{GetUserDefaultLocaleName, GetUserDefaultUILanguage};
use windows::Win32::System::Environment::GetEnvironmentVariableW;
use windows::Win32::System::SystemServices::{LANG_POLISH, LOCALE_NAME_MAX_LENGTH};

// Lists of choices ("First|Second") are translated as a whole. Counted texts have two forms in English, three in Polish.
static POLISH: &[(&str, &str)] = &[
        // ---- menus, tips and panels
        ("Always open on this monitor", "Zawsze otwieraj na tym monitorze"),
        ("Anywhere", "Gdziekolwiek"),
        ("On the main monitor, whichever it is", "Na głównym monitorze, którykolwiek nim jest"),
        ("On the monitor with the mouse", "Na monitorze z myszą"),
        ("Where it was last", "Tam, gdzie ostatnio"),
        ("Also when I open it from another bar", "Także gdy otwieram z innego paska"),
        ("As large as the app likes", "Rozmiar według aplikacji"),
        ("How it opens", "Jak się otwiera"),
        ("Move all to other monitor", "Przenieś wszystkie na drugi monitor"),
        ("Move to other monitor", "Przenieś na drugi monitor"),
        ("Move to the %1", "Przenieś na %1"),
        ("Move to %1", "Przenieś na %1"),
        ("Open new window here", "Otwórz nowe okno tutaj"),
        ("Unpin from this taskbar", "Odepnij od tego paska"),
        ("Pin to this taskbar", "Przypnij do tego paska"),
        ("Already on this taskbar", "Już jest na tym pasku"),
        ("Open with %1", "Otwórz w %1"),
        ("Choose another icon\u{2026}", "Wybierz inną ikonę\u{2026}"),
        ("Its own icon again", "Przywróć własną ikonę"),
        ("Restore", "Przywróć"),
        ("Minimize", "Minimalizuj"),
        ("Restore size", "Przywróć rozmiar"),
        ("Maximize", "Maksymalizuj"),
        ("Close all windows", "Zamknij wszystkie okna"),
        ("Close window", "Zamknij okno"),
        ("Open %1", "Otwórz %1"),
        ("Show window titles", "Pokazuj tytuły okien"),
        ("One button per app", "Jeden przycisk na aplikację"),
        ("Centre the buttons", "Wyśrodkuj przyciski"),
        ("Hide the bar until the mouse is at the edge", "Ukrywaj pasek, dopóki mysz nie jest przy krawędzi"),
        ("Search button", "Przycisk wyszukiwania"),
        ("Task view button", "Przycisk widoku zadań"),
        ("Widgets button", "Przycisk widżetów"),
        ("Notification bell", "Dzwonek powiadomień"),
        ("RustyBar settings\u{2026}", "Ustawienia RustyBar\u{2026}"),
        ("RustyBar settings", "RustyBar \u{2013} ustawienia"),
        ("Design this bar\u{2026}", "Zaprojektuj ten pasek\u{2026}"),
        ("Use another design", "Użyj innego motywu"),
        ("Buttons and layout", "Przyciski i układ"),
        ("Start with Windows", "Uruchamiaj z Windows"),
        ("Task Manager", "Menedżer zadań"),
        ("Choose which tray icons stay visible", "Wybierz widoczne ikony zasobnika"),
        ("Windows display settings", "Ustawienia ekranu Windows"),
        ("Show Windows taskbar for a moment", "Pokaż na chwilę pasek zadań Windows"),
        ("RustyBar was closed by an error several times, so it stays closed for now. The Windows taskbar is back.\n\nYou can start RustyBar again at any time.",
         "Błąd zamknął RustyBar kilka razy, więc na razie pozostaje zamknięty. Pasek zadań Windows wrócił.\n\nRustyBar można w każdej chwili uruchomić ponownie."),
        ("MultiBar, the old version, is still running. Close it first, then start RustyBar again.", "MultiBar, stara wersja, nadal działa. Najpierw ją zamknij, a potem ponownie uruchom RustyBar."),
        ("Exit RustyBar %1 (brings the Windows taskbar back)", "Zamknij RustyBar %1 (przywraca pasek zadań Windows)"),
        ("There is no picture in that file that RustyBar can use.", "W tym pliku nie ma obrazu, którego RustyBar może użyć."),
        ("Search", "Szukaj"),
        ("Task view", "Widok zadań"),
        ("Widgets", "Widżety"),
        ("Notifications", "Powiadomienia"),
        ("No notifications", "Brak powiadomień"),
        ("Open on the main monitor", "Otwórz na głównym monitorze"),
        ("%1 new notification|%1 new notifications", "%1 nowe powiadomienie|%1 nowe powiadomienia|%1 nowych powiadomień"),
        ("%1 window|%1 windows", "%1 okno|%1 okna|%1 okien"),
        ("Show hidden tray icons", "Pokaż ukryte ikony zasobnika"),
        ("No hidden tray icons", "Brak ukrytych ikon zasobnika"),
        ("Show desktop", "Pokaż pulpit"),
        ("Previous", "Poprzedni"),
        ("Pause", "Wstrzymaj"),
        ("Play", "Odtwórz"),
        ("Next", "Następny"),
        ("Processor %1%, memory %2%", "Procesor %1%, pamięć %2%"),
        ("today", "dzisiaj"),
        ("%1 day|%1 days", "%1 dzień|%1 dni|%1 dni"),
        ("%1 week|%1 weeks", "%1 tydzień|%1 tygodnie|%1 tygodni"),
        ("in %1", "za %1"),
        ("%1 ago", "%1 temu"),
        ("Frequent", "Często używane"),
        ("Recent", "Ostatnie"),
        ("Tasks", "Zadania"),
        ("No speakers", "Brak głośników"),
        ("Play sound through", "Odtwarzaj dźwięk przez"),
        ("Network", "Sieć"),
        ("Sound", "Dźwięk"),
        ("Display", "Ekran"),
        ("Windows' panel", "Panel Windows"),
        ("Not connected", "Brak połączenia"),
        ("Network cable: internet access", "Kabel sieciowy: jest internet"),
        ("Network cable: no internet", "Kabel sieciowy: brak internetu"),
        ("Wi-Fi: internet access", "Wi-Fi: jest internet"),
        ("Wi-Fi: no internet", "Wi-Fi: brak internetu"),
        ("Sound: muted", "Dźwięk: wyciszony"),
        ("Sound: %1%", "Dźwięk: %1%"),
        ("Battery: %1%", "Bateria: %1%"),
        ("Battery: %1%, plugged in", "Bateria: %1%, podłączona"),
        ("Quick settings", "Szybkie ustawienia"),
        (concat!("RustyBar will hide the Windows taskbar and show its own bar on every monitor.\n\nIt does not change any Windows settings. To get the normal taskbar back at any time:\n",
         "  \u{2022}  right-click an empty part of the bar and choose Exit, or\n  \u{2022}  press Ctrl + Alt + Shift + Q.\n\nStart RustyBar?"),
         concat!("RustyBar ukryje pasek zadań Windows i pokaże własny pasek na każdym monitorze.\n\nNie zmienia żadnych ustawień Windows. Zwykły pasek zadań można przywrócić w każdej chwili:\n",
         "  \u{2022}  kliknij puste miejsce paska prawym przyciskiem i wybierz Zamknij albo\n  \u{2022}  naciśnij Ctrl + Alt + Shift + Q.\n\nUruchomić RustyBar?")),
        // names of monitors, also used inside other texts
        ("monitor", "monitor"), ("main", "główny"), ("upper", "górny"), ("middle", "środkowy"), ("lower", "dolny"), ("left", "lewy"), ("right", "prawy"),
        ("far left", "skrajny lewy"), ("far right", "skrajny prawy"),

        // ---- the window with the settings
        ("Home", "Główna"), ("Monitors", "Monitory"), ("Apps", "Aplikacje"), ("Behaviour", "Zachowanie"), ("Designer", "Projektant"), ("General", "Ogólne"),
        ("Find a setting", "Znajdź ustawienie"),
        ("Undo", "Cofnij"), ("Redo", "Ponów"),
        ("All monitors", "Wszystkie monitory"),
        ("%1 (own design)", "%1 (własny motyw)"),
        ("%1, own design", "%1, własny motyw"),
        ("Use the shared one again", "Wróć do wspólnego"),
        ("Monitor", "Monitor"), ("Settings for", "Ustawienia dla"), ("Design for", "Motyw dla"),
        ("Every change counts at once.", "Każda zmiana działa od razu."),
        ("Use on my bars", "Użyj na moich paskach"), ("Save design", "Zapisz motyw"), ("Start RustyBar", "Uruchom RustyBar"),
        ("Preview", "Podgląd"), ("Stop preview", "Wyłącz podgląd"),
        ("Your bars show this design until you stop the preview.", "Paski pokazują ten motyw, dopóki nie wyłączysz podglądu."), ("Your bars have their previous design again.", "Paski mają znów poprzedni motyw."),
        ("The preview could not be shown.", "Nie udało się pokazać podglądu."),
        ("Your bars only show a preview of this design. Use it on them from now on?\n\nNo: the previous design comes back.", "Paski pokazują tylko podgląd tego motywu. Zastosować go na stałe?\n\nNie: wróci poprzedni motyw."),
        ("No bar", "Bez paska"),
        ("Your bars use \u{201C}%1\u{201D}. Ctrl + Z takes it back.", "Twoje paski używają motywu \u{201E}%1\u{201D}. Ctrl + Z to cofa."),
        ("%1: \u{201C}%2\u{201D}. Ctrl + Z takes it back.", "%1: \u{201E}%2\u{201D}. Ctrl + Z to cofa."),
        ("The bars are not running.", "Paski nie są uruchomione."), ("Your bar is running.", "Twój pasek działa."), ("Running on %1 monitors.", "Paski działają na %1 monitorach."),
        ("Start the bars", "Uruchom paski"), ("Stop the bars", "Zatrzymaj paski"),
        ("First steps", "Pierwsze kroki"),
        ("1  Choose a design", "1  Wybierz motyw"), ("Many to start from, and most of them move", "Jest ich wiele, a większość się rusza"),
        ("2  Add a picture of yours", "2  Dodaj własny obraz"), ("Or draw on the bar, or use an animation", "Albo rysuj po pasku lub użyj animacji"),
        ("3  Say where apps open", "3  Gdzie otwierać aplikacje"), ("For all apps, or one by one", "Dla wszystkich lub dla każdej osobno"),
        ("Change the look", "Zmień wygląd"), ("Designs, colours, pictures, movement", "Motywy, kolory, obrazy, ruch"),
        ("Where apps open", "Gdzie otwierają się aplikacje"), ("Rules for all apps and for single ones", "Reguły ogólne i dla aplikacji"),
        ("Clicks and previews", "Kliknięcia i podglądy"), ("What the mouse does on the bar", "Co robi mysz na pasku"),
        ("Each monitor", "Każdy monitor"), ("A design of its own, place, size, hiding", "Własny motyw, miejsce, ukrywanie"),
        ("Try another look", "Wypróbuj inny wygląd"), ("All designs", "Wszystkie"),
        ("Changed most often", "Najczęściej zmieniane"),
        ("These count for one monitor now. Choose \u{201C}All monitors\u{201D} at the top to change every bar.", "Dotyczą teraz jednego monitora. Aby zmieniać każdy pasek, wybierz \u{201E}Wszystkie monitory\u{201D} u góry."),
        ("Start and apps in the middle", "Start i aplikacje na środku"),
        ("What you choose here counts for every monitor. Click one above to give it a design and settings of its own.", "To, co tu wybierzesz, dotyczy wszystkich monitorów. Kliknij monitor powyżej, aby nadać mu własny motyw i ustawienia."),
        ("It has a design of its own. \u{201C}Use the shared one again\u{201D} at the top takes that back.", "Ma własny motyw. \u{201E}Wróć do wspólnego\u{201D} u góry to cofa."),
        ("It follows \u{201C}All monitors\u{201D} until you change something here.", "Ma to samo, co \u{201E}Wszystkie monitory\u{201D}, dopóki czegoś tu nie zmienisz."),
        ("Use it on every monitor", "Użyj na każdym monitorze"),
        ("This design is for every monitor. Ctrl + Z brings their own ones back.", "Ten motyw jest dla wszystkich monitorów. Ctrl + Z przywraca im własne."),
        ("Every bar uses these settings now. Ctrl + Z takes it back.", "Każdy pasek używa teraz tych ustawień. Ctrl + Z to cofa."),
        ("Design of all bars", "Motyw wszystkich pasków"), ("Design of this monitor", "Motyw tego monitora"),
        ("Show others", "Pokaż inne"), ("Open the designer", "Otwórz projektanta"),
        ("Choose by name", "Wybierz po nazwie"), ("The same as all monitors", "Taki jak wszystkie monitory"), ("The same as all monitors (now)", "Taki jak wszystkie (teraz)"),
        ("One you made for it", "Zrobiony dla niego"), ("By name", "Po nazwie"), ("Its windows", "Okna"),
        ("Add an app\u{2026}", "Dodaj aplikację\u{2026}"), ("That app is in the list already.", "Ta aplikacja już jest na liście."), ("Added at the end of the list.", "Dodano na końcu listy."),
        ("Icons of your apps", "Ikony Twoich aplikacji"), ("Any picture or program icon instead of the app's own.", "Dowolny obraz lub ikona programu zamiast własnej ikony aplikacji."),
        ("The rules could not be saved.", "Nie udało się zapisać reguł."),
        ("A design for single apps", "Motyw dla wybranych aplikacji"),
        ("The bar of a monitor looks like this while that app is in use there. Its height and place stay.", "Pasek monitora wygląda tak, gdy używasz na nim tej aplikacji. Wysokość i miejsce się nie zmieniają."),
        ("%1 (deleted)", "%1 (usunięty)"),
        ("Choose an app\u{2026}", "Wybierz aplikację\u{2026}"), ("Add one", "Dodaj"), ("Add another", "Dodaj kolejną"),
        ("With two or more monitors", "Przy co najmniej dwóch monitorach"), ("This needs a second monitor. What you chose stays as it is.", "Do tego potrzebny jest drugi monitor. Twój wybór pozostaje bez zmian."),
        ("Only one monitor is connected. What you chose for others is kept until they are back.", "Podłączony jest tylko jeden monitor. Ustawienia pozostałych czekają na ich powrót."),
        ("These rules rest while only one monitor is connected. They stay as you set them.", "Te reguły nie działają, gdy podłączony jest tylko jeden monitor. Pozostają bez zmian."),
        ("Another design", "Inny motyw"), ("Never|Every day|A random one each time the PC starts", "Nigdy|Codziennie|Losowy przy każdym starcie komputera"),
        ("Taken from", "Wybierany z"), ("Ready-made ones|My own ones|All of them", "Gotowych|Moich własnych|Wszystkich"), ("Another one now", "Wylosuj teraz"),
        ("You have no designs of your own yet.", "Nie masz jeszcze własnych motywów."), ("Your bars have \u{201C}%1\u{201D} now.", "Paski mają teraz motyw \u{201E}%1\u{201D}."),
        ("For every app that has no rule of its own below.", "Dla każdej aplikacji, która nie ma poniżej własnej reguły."),
        ("Rules for single apps", "Reguły dla wybranych aplikacji"),
        ("Your pinned and open apps. A rule counts however the app is started, except by a click on another monitor's bar.", "Przypięte i otwarte aplikacje. Reguła działa zawsze, oprócz kliknięcia na pasku innego monitora."),
        ("No rule", "Bez reguły"), ("Main monitor", "Główny monitor"), ("Where the mouse is", "Tam, gdzie mysz"), ("A monitor that is off now", "Monitor teraz wyłączony"),
        ("On the bars", "Na paskach"), ("Also from other bars", "Też z innych pasków"),
        ("A look that changes by itself", "Wygląd, który sam się zmienia"),
        ("The place of the bar, what clicks do and your own parts stay as they are.", "Miejsce paska, działanie kliknięć i własne elementy pozostają bez zmian."),
        ("Off", "Wyłączone"), ("Design at night", "Motyw na noc"),
        ("Clicks and the mouse wheel", "Kliknięcia i kółko myszy"), ("Keys", "Klawisze"), ("Previews and names", "Podglądy i nazwy"), ("Hiding", "Ukrywanie"),
        ("Buttons and windows", "Przyciski i okna"), ("Clock and status icons", "Zegar i ikony stanu"),
        ("Language (Język)", "Język (Language)"), ("Of the bars, their menus and this window.", "Pasków, ich menu i tego okna."), ("As Windows|English|Polski", "Jak Windows|English|Polski"),
        ("The language could not be saved.", "Nie udało się zapisać języka."),
        ("The bars are there as soon as you sign in.", "Paski pojawiają się zaraz po zalogowaniu."),
        ("The bars are running", "Paski działają"), ("The bars are not running", "Paski nie są uruchomione"),
        ("Stopping them brings the Windows taskbar back.", "Zatrzymanie przywraca pasek zadań Windows."), ("The Windows taskbar is in use.", "Używany jest pasek zadań Windows."),
        ("Your settings", "Twoje ustawienia"), ("Keep a copy", "Zachowaj kopię"),
        ("Everything you have set up, in one file: designs, pictures, behaviour, rules, pins and chosen icons.", "Wszystko, co ustawisz, w jednym pliku: motywy, obrazy, zachowanie, reguły, przypięcia i wybrane ikony."),
        ("Saved, but without some of the icons or designs of your own.", "Zapisano, ale bez niektórych wybranych ikon lub własnych motywów."),
        ("Another program is using your settings. Try again in a moment.", "Inny program używa teraz Twoich ustawień. Spróbuj ponownie za chwilę."),
        ("Another program is using your settings. They can be changed as soon as it lets go of them.", "Inny program używa teraz Twoich ustawień. Będzie można je zmienić, gdy tylko je zwolni."),
        ("A file with your settings was damaged. The version before your last change is in use.", "Plik z ustawieniami był uszkodzony. Używana jest wersja sprzed ostatniej zmiany."),
        ("Save a copy\u{2026}", "Zapisz kopię\u{2026}"), ("Saved.", "Zapisano."), ("The file could not be saved.", "Nie udało się zapisać pliku."),
        ("My settings.rustybarset", "Moje ustawienia.rustybarset"), ("My design.rustybar", "Mój motyw.rustybar"),
        ("Use a copy", "Użyj kopii"), ("Replaces what is set now. Ctrl + Z takes all of it back until you close this window.", "Zastępuje obecne ustawienia. Ctrl + Z cofa wszystko, dopóki nie zamkniesz tego okna."), ("Open a copy\u{2026}", "Otwórz kopię\u{2026}"),
        ("That file is not a copy of RustyBar settings.", "Ten plik nie jest kopią ustawień RustyBar."),
        ("The copy could not be used. Your settings are as they were.", "Nie udało się użyć kopii. Twoje ustawienia są takie jak przedtem."),
        ("Your bars use these settings now. Some pictures or apps in the copy could not be used.", "Twoje paski używają teraz tych ustawień. Niektórych obrazów lub aplikacji z kopii nie dało się użyć."),
        ("This copy has buttons that open programs or addresses. Use it only if it is your own.", "Ta kopia ma przyciski, które otwierają programy lub adresy. Użyj jej tylko, jeśli jest Twoja."),
        ("Your bars use these settings now.", "Twoje paski używają teraz tych ustawień."),
        ("Default settings", "Ustawienia domyślne"), ("Load default settings\u{2026}", "Wczytaj domyślne\u{2026}"),
        ("The design, the behaviour and where apps open, as they were at first. Saved designs, pictures, pins and rules for single apps stay.", "Motyw, zachowanie i miejsce otwierania aplikacji jak na początku. Zapisane motywy, obrazy, przypięcia i reguły pojedynczych aplikacji zostają."),
        ("Load the default settings for every bar? This changes the design, the behaviour and where apps open.\n\nCtrl + Z brings them back until you close this window.", "Wczytać domyślne ustawienia każdego paska? Zmieni to motyw, zachowanie i miejsce otwierania aplikacji.\n\nCtrl + Z przywraca je, dopóki nie zamkniesz tego okna."),
        ("Your bars use the default settings now.", "Paski używają teraz ustawień domyślnych."),
        ("Folder with the settings", "Folder z ustawieniami"), ("Also has the log, with program names but no window titles.", "Jest tam też dziennik: nazwy programów, bez tytułów okien."), ("Open", "Otwórz"),
        ("Windows key", "Klawisz Windows"), ("Start, on the monitor of the window in use", "Start na monitorze używanego okna"),
        ("Windows key + 1 to 9", "Klawisz Windows + 1 do 9"), ("The first nine apps on that bar; with Shift a new window", "Pierwsze dziewięć aplikacji paska; z Shift nowe okno"),
        ("Ends RustyBar and brings the Windows taskbar back", "Zamyka RustyBar i przywraca pasek zadań Windows"),
        ("Ctrl + Alt + Shift + 1 to 3", "Ctrl + Alt + Shift + 1 do 3"), ("What you choose on the page Behaviour", "To, co wybierzesz na stronie Zachowanie"),
        ("Finds a setting in this window", "Szuka ustawienia w tym oknie"), ("Undo and redo in this window", "Cofanie i ponawianie w tym oknie"),

        // ---- rules for where apps open
        ("Opened from a bar", "Otwarte z paska"), ("A click on a pinned app, or Open new window.", "Kliknięcie przypiętej aplikacji lub \u{201E}Otwórz nowe okno\u{201D}."),
        ("On the monitor of that bar|Where the app likes", "Na monitorze tego paska|Gdzie chce aplikacja"),
        ("Opened from Start or search", "Otwarte ze Startu lub wyszukiwania"), ("Also from the Windows key.", "Także klawiszem Windows."),
        ("On the monitor where Start was open|On the monitor with the mouse|On the main monitor|Where the app likes", "Na monitorze, gdzie był Start|Na monitorze z myszą|Na głównym monitorze|Gdzie chce aplikacja"),
        ("Opened from the desktop", "Otwarte z pulpitu"), ("Icons, and files that open in a new window.", "Ikony oraz pliki otwierane w nowym oknie."),
        ("On the monitor of the icon|On the main monitor|Where the app likes", "Na monitorze ikony|Na głównym monitorze|Gdzie chce aplikacja"),
        ("Everything else", "Wszystko inne"), ("Links, windows that other programs open, and apps that start with Windows.", "Linki, okna otwierane przez inne programy i aplikacje startujące z Windows."),
        ("Where the app likes|On the monitor with the mouse|On the monitor of the window in use|On the main monitor|With the other windows of that app|Where the app was last",
         "Gdzie chce aplikacja|Na monitorze z myszą|Na monitorze używanego okna|Na głównym monitorze|Przy innych oknach tej aplikacji|Tam, gdzie była ostatnio"),
        ("A window that is brought to its monitor", "Okno przeniesione na swój monitor"), ("Keeps its size and place|Goes to the middle|Fills the monitor", "Zachowuje rozmiar i miejsce|Trafia na środek|Wypełnia monitor"),
        ("Apps that jump back", "Aplikacje, które wracają"), ("Some apps move back to where they were while they start. RustyBar can bring them here again.", "Niektóre przy starcie wracają na dawne miejsce. RustyBar może je znów przenieść."),
        ("For a moment|For 10 seconds|Leave them", "Przez chwilę|Przez 10 sekund|Zostaw je"),
        ("As the app likes|In the middle|Fills the monitor|Left half|Right half|Upper half|Lower half", "Jak chce aplikacja|Na środku|Cały monitor|Lewa połowa|Prawa połowa|Górna połowa|Dolna połowa"),

        // ---- the designer
        ("The design could not be saved.", "Nie udało się zapisać motywu."), ("The settings could not be saved.", "Nie udało się zapisać ustawień."),
        ("Saved. Your bars show the design of the day or night now, see Behaviour.", "Zapisano. Paski mają teraz motyw dnia lub nocy, zobacz Zachowanie."),
        ("Your bars now look like this.", "Twoje paski tak teraz wyglądają."), ("Saved. RustyBar uses it the next time it starts.", "Zapisano. RustyBar użyje tego przy następnym uruchomieniu."),
        ("Keep the changes to your bars?", "Zachować zmiany pasków?"),
        ("Files", "Pliki"), ("Browser", "Przeglądarka"), ("Mail", "Poczta"), ("Chat", "Czat"), ("Photos", "Zdjęcia"), ("Code", "Kod"), ("Game", "Gra"),
        ("Documents", "Dokumenty"), ("Downloads", "Pobrane"), ("%1 - second window", "%1 - drugie okno"), ("%1 - third window", "%1 - trzecie okno"), ("%1 (other monitor)", "%1 (drugi monitor)"),
        ("Opens Task Manager on the real bar.", "Na prawdziwym pasku otwiera Menedżera zadań."), ("A right click leads to its settings.", "Prawy przycisk myszy prowadzi do ustawień."),
        ("On the real bar this opens %1", "Na prawdziwym pasku otwiera to %1"), ("Opens Windows' quick settings on the real bar.", "Na prawdziwym pasku otwiera szybkie ustawienia Windows."),
        ("This is the real panel: it changes your volume.", "To prawdziwy panel: zmienia głośność."), ("The real panel, for monitors where Windows cannot show its own.", "Prawdziwy panel, dla monitorów, na których Windows nie pokaże swojego."),
        ("Opens Windows' calendar on the real bar.", "Na prawdziwym pasku otwiera kalendarz Windows."), ("The main monitor opens Windows' own calendar instead.", "Na głównym monitorze otwiera się kalendarz Windows."),
        ("%1 opens on the real bar.", "%1: otwiera się na prawdziwym pasku."),
        ("A full-screen game or video", "Gra lub film na pełnym ekranie"), ("No bar here. The windows of this monitor are on the main bar.", "Tu nie ma paska. Okna tego monitora są na głównym pasku."),
        ("The bar is hidden. Move the mouse to this edge.", "Pasek jest ukryty. Przesuń mysz do tej krawędzi."),
        ("Strength", "Siła"), ("Automatic", "Auto"),
        ("Designs", "Motywy"), ("Layout", "Układ"), ("Size and place", "Rozmiar i miejsce"), ("Background", "Tło"), ("App buttons", "Przyciski aplikacji"), ("App boxes", "Ramki aplikacji"),
        ("Effects", "Efekty"), ("Animation", "Animacja"), ("Clock", "Zegar"), ("Start button", "Przycisk Start"), ("Tray and extras", "Zasobnik i dodatki"), ("Own pictures", "Własne obrazy"),
        ("Own parts", "Własne elementy"), ("Text and colours", "Tekst i kolory"), ("Mouse and clicks", "Mysz i kliknięcia"), ("Night", "Noc"),
        ("Click the dot to go back to the standard value.", "Kliknij kropkę, aby wrócić do wartości standardowej."),
        ("\u{201C}Transparency effects\u{201D} are off in Windows, so nothing blurs", "\u{201E}Efekty przezroczystości\u{201D} są wyłączone w Windows"),
        ("%1, needs another setting there first", "%1, wymaga tam najpierw innego ustawienia"),
        ("Program, file, folder or address", "Program, plik lub adres"), ("Choose\u{2026}", "Wybierz\u{2026}"),
        ("No setting is called that. Parts such as the clock are added and moved on the Layout page.", "Nie ma takiego ustawienia. Elementy, np. zegar, dodaje się i przesuwa na stronie Układ."),
        ("Week number", "Nr tygodnia"), ("Week {week}", "Tydzień {week}"), ("World clock", "Czas na świecie"), ("New York|{time New York}", "Nowy Jork|{time New York}"),
        ("Countdown", "Odliczanie"), ("{days %1-01-01} days|to %1", "{days %1-01-01} dni|do %1"), ("Free space", "Wolne miejsce"), ("Weekday", "Dzień tygodnia"),
        ("Folder button", "Folder"), ("Website button", "Strona"), ("Weather", "Pogoda"), ("Examples", "Przykłady"),
        ("All three own parts are in use. Empty one first.", "Wszystkie trzy własne elementy są zajęte. Najpierw opróżnij jeden."),
        (concat!("Live values in a text: {time}  {time HH:mm:ss}  {time Tokyo}  {time utc+9}  {date}  {date dddd}  {week}  {days 2027-06-30}  {cpu}  {memory}  {battery}  {volume}  {free C}  {uptime}.  ",
         "A | starts a second line."),
         concat!("Zmienne wartości w tekście: {time}  {time HH:mm:ss}  {time Tokyo}  {time utc+9}  {date}  {date dddd}  {week}  {days 2027-06-30}  {cpu}  {memory}  {battery}  {volume}  {free C}  {uptime}.  ",
         "Znak | zaczyna drugą linię.")),
        ("One of its pictures is missing. Save it as a file to pass on the pictures too.", "Brakuje jednego z obrazów. Aby przekazać też obrazy, zapisz motyw jako plik."),
        ("Its buttons open nothing until you say what, on the Own parts page.", "Jego przyciski nic nie otwierają, dopóki nie ustawisz tego na stronie Własne elementy."),
        ("Name for this design", "Nazwa tego motywu"), ("Save as my own", "Zapisz jako własny"), ("Saved as \u{201C}%1\u{201D}.", "Zapisano jako \u{201E}%1\u{201D}."), ("That name does not work for a file.", "Ta nazwa nie nadaje się na nazwę pliku."),
        ("You already have a design called \u{201C}%1\u{201D}. Replace it?", "Masz już motyw o nazwie \u{201E}%1\u{201D}. Zastąpić go?"),
        ("Surprise me", "Zaskocz mnie"), ("Colours from my wallpaper", "Kolory z mojej tapety"), ("There is no wallpaper picture to take colours from.", "Nie ma tapety, z której można wziąć kolory."),
        ("Copy", "Kopiuj"), ("Copied as text. Anyone with RustyBar can paste it.", "Skopiowano jako tekst. Każdy, kto ma RustyBar, może go wkleić."),
        ("Paste", "Wklej"), ("Pasted.", "Wklejono."), ("There is no RustyBar design on the clipboard.", "W schowku nie ma motywu RustyBar."),
        ("Open file\u{2026}", "Otwórz plik\u{2026}"), ("That file is not a RustyBar design.", "Ten plik nie jest motywem RustyBar."), ("Save file\u{2026}", "Zapisz plik\u{2026}"),
        ("Yours", "Twój"), ("Delete your design \u{201C}%1\u{201D}?", "Usunąć Twój motyw \u{201E}%1\u{201D}?"),
        ("What happens when you click where the bar is empty. Try it on the preview above.", "Co się dzieje po kliknięciu pustego miejsca paska. Wypróbuj na podglądzie powyżej."),
        ("Nothing plays now, because \u{201C}Buttons move\u{201D} below is set to \u{201C}Not at all\u{201D}.", "Teraz nic się nie dzieje, bo \u{201E}Ruch przycisków\u{201D} poniżej jest wyłączony."),
        ("Buttons", "Przyciski"), ("Buttons and everything else", "Przyciski i cała reszta"),
        ("Follows the mouse on the bar", "Podąża za myszą na pasku"), ("Costs nothing while the mouse is elsewhere. Try it on the preview above.", "Nic nie kosztuje, gdy mysz jest gdzie indziej. Wypróbuj na podglądzie powyżej."),
        ("Left", "Z lewej"), ("Centre", "Środek"), ("Right", "Z prawej"), ("Top", "U góry"), ("Middle", "Środek"), ("Bottom", "U dołu"),
        ("Start and apps", "Start i aplikacje"), ("In the middle", "Na środku"), ("Everything back to normal", "Przywróć zwykły układ"),
        ("Drag the parts here, or on the bar above. The bottom row takes them off the bar. A right click on the bar leads to a part\u{2019}s settings.",
         "Przeciągaj elementy tutaj lub na pasku powyżej. Dolny rząd usuwa je z paska. Prawy przycisk na pasku prowadzi do ustawień elementu."),
        ("Not on the bar", "Poza paskiem"),
        ("Windows", "Okna"), ("None", "Brak"), ("Few", "Kilka"), ("Many", "Dużo"), ("Behind", "Tło"), ("Mine", "Moje"), ("Light", "Jasne"), ("Dark", "Ciemne"),
        ("View", "Widok"), ("Actual size", "Naturalny"), ("Close up", "Zbliżenie"), ("Whole screen", "Cały ekran"),
        ("Badges and progress", "Znaczki i postęp"), ("Full screen", "Pełny ekran"), ("Before", "Przedtem"), ("New design", "Nowy motyw"),
        ("Tray icons", "Ikony zasobnika"), ("Status", "Stan"), ("Bell", "Dzwonek"), ("Music buttons", "Przyciski muzyki"), ("Processor and memory", "Procesor i pamięć"),
        ("Own part 1", "Własny element 1"), ("Own part 2", "Własny element 2"), ("Own part 3", "Własny element 3"), ("Space", "Odstęp"), ("Line", "Linia"),
        // files
        ("Pictures, icons and programs", "Obrazy, ikony i programy"), ("All files", "Wszystkie pliki"), ("Pictures, animations and videos", "Obrazy, animacje i filmy"), ("Programs", "Programy"),
        ("Programs and shortcuts", "Programy i skróty"), ("RustyBar designs", "Motywy RustyBar"),

        // ---- own pictures and drawing
        ("An animation with %1 picture.|An animation with %1 pictures.", "Animacja: %1 obraz.|Animacja: %1 obrazy.|Animacja: %1 obrazów."), ("Here it is.", "Gotowe."),
        ("Still busy with the last file.", "Poprzedni plik jest jeszcze wczytywany."), ("Reading the picture\u{2026}", "Wczytuję obraz\u{2026}"),
        ("The picture could not be saved.", "Nie udało się zapisać obrazu."), ("There is no picture on the clipboard.", "W schowku nie ma obrazu."), ("The drawing could not be saved.", "Nie udało się zapisać rysunku."),
        ("Your pictures", "Twoje obrazy"), ("Click one to use it again. A drawing goes over the picture, so both can be on the bar.", "Kliknij, aby użyć ponownie. Rysunek leży nad obrazem, więc na pasku mogą być oba."),
        ("A design uses it, so it stays."  , "Używa go motyw, więc zostaje."), ("Delete \u{201C}%1\u{201D}? The original file is not touched.", "Usunąć \u{201E}%1\u{201D}? Oryginalny plik pozostanie nietknięty."),
        ("Show fewer", "Pokaż mniej"), ("Show all %1", "Pokaż wszystkie (%1)"), ("Picture", "Obraz"), ("Pasted", "Wklejony"), ("Drawing", "Rysunek"),
        ("Your own picture or animation", "Twój obraz lub animacja"),
        ("A photo, a pattern, a GIF, or a video (its first 20 seconds, without sound). You can also drop a file on this window. RustyBar keeps its own copy.",
         "Zdjęcie, wzór, GIF lub film (pierwsze 20 sekund, bez dźwięku). Plik można też upuścić na to okno. RustyBar robi własną kopię."),
        ("Choose a picture or animation\u{2026}", "Wybierz obraz lub animację\u{2026}"), ("Paste a picture", "Wklej obraz"), ("Take the colours of the picture", "Weź kolory z obrazu"), ("Remove it", "Usuń"),
        ("Draw on the bar", "Rysuj po pasku"), ("Shift keeps it straight. A right click takes the colour under the mouse.", "Shift prostuje linię. Prawy przycisk pobiera kolor spod myszy."),
        ("Pencil", "Ołówek"), ("Soft brush", "Pędzel"), ("Neon", "Neon"), ("Spray", "Spray"), ("Eraser", "Gumka"), ("Box", "Prostokąt"), ("Circle", "Koło"), ("Fill", "Wypełnij"), ("Stamp", "Pieczątka"), ("Text", "Tekst"),
        ("Other\u{2026}", "Inny\u{2026}"), ("Rainbow", "Tęcza"), ("Both halves alike", "Obie połowy takie same"), ("Filled", "Wypełnione"),
        ("Star", "Gwiazda"), ("Heart", "Serce"), ("Snowflake", "Śnieżynka"), ("Tree", "Drzewo"), ("Moon", "Księżyc"), ("Lightning", "Piorun"), ("Flower", "Kwiat"), ("Paw", "Łapa"), ("Note", "Nuta"), ("Cloud", "Chmura"),
        ("My picture\u{2026}", "Mój obraz\u{2026}"), ("Hello", "Cześć"), ("What to write", "Co napisać"), ("Bold", "Pogrubienie"),
        ("Click on the bar to place it. The font is the one of the bar.", "Kliknij pasek, aby umieścić tekst. Czcionka jest taka jak na pasku."),
        ("Click on a closed shape, or on the empty bar.", "Kliknij zamknięty kształt lub pusty pasek."), ("Hold the mouse button and draw.", "Przytrzymaj przycisk myszy i rysuj."),
        ("Size", "Rozmiar"), ("Zoom", "Zoom"), ("Show the buttons", "Pokaż przyciski"), ("Clear", "Wyczyść"),
        ("Picture %1 of %2", "Obraz %1 z %2"), ("To make it move, add a second picture:", "Aby się ruszał, dodaj drugi obraz:"), ("Add a copy", "Dodaj kopię"), ("Add an empty one", "Dodaj pusty"), ("Remove", "Usuń"),
        ("Each", "Każdy"), ("See the one before", "Pokaż poprzedni"), ("Draw on all", "Rysuj na wszystkich"), ("Or let the drawing move by itself:", "Albo niech rysunek sam się rusza:"),
        ("Wave", "Fala"), ("Pulse", "Pulsowanie"), ("Bounce", "Podskoki"), ("Twinkle", "Migotanie"), ("Change colours", "Zmiana kolorów"),
        ("That picture could not be read.", "Nie udało się odczytać tego obrazu."), ("There is too little room left on the disk.", "Na dysku jest za mało miejsca."), ("That file is too large. 200 MB is the most.", "Ten plik jest za duży. Limit to 200 MB."),
        ("This kind of file is not a picture RustyBar can read.", "RustyBar nie potrafi odczytać tego rodzaju pliku."), ("That picture is too large.", "Ten obraz jest za duży."), ("That video is too large. 4K is the most: 4096 x 2160.", "Ten film jest za duży. Limit to 4K: 4096 x 2160."),

        // ---- settings of a design, by page
        ("Screen edge", "Krawędź ekranu"), ("Bottom|Top|Left|Right", "Dół|Góra|Lewa|Prawa"), ("Thickness", "Grubość"), ("Only as long as its contents", "Tylko tak długi, jak zawartość"), ("Length", "Długość"),
        ("Distance from the edge", "Odległość od krawędzi"), ("Space at both ends", "Odstęp na obu końcach"), ("No bar on this monitor", "Bez paska na tym monitorze"),
        ("Maximized windows stop at the bar", "Zmaksymalizowane okna kończą się przy pasku"), ("Hide until the mouse is at the edge", "Ukryj, dopóki mysz nie jest przy krawędzi"),
        ("Hide it", "Ukrywaj"), ("Always|When a window is in its way|When a window is maximized", "Zawsze|Gdy okno mu przeszkadza|Gdy okno zmaksymalizowane"), ("Come out after", "Pokaż po"), ("Hide after", "Ukryj po"),
        ("Colours", "Kolory"), ("As Windows|Dark|Light", "Jak Windows|Ciemne|Jasne"), ("Blend into a second colour", "Przejście w drugi kolor"), ("No|Across|Down", "Nie|W poprzek|W dół"), ("Second colour", "Drugi kolor"),
        ("Opacity", "Krycie"), ("Blur what is behind", "Rozmyj to, co z tyłu"), ("Round corners", "Zaokrąglenie rogów"), ("Outline", "Obrys"), ("Outline colour", "Kolor obrysu"),
        ("Thin line towards the desktop", "Cienka linia od strony pulpitu"), ("Opaque while a window is maximized", "Nieprzezroczysty przy zmaksymalizowanym oknie"), ("Strength while the mouse is elsewhere", "Widoczność bez myszy na pasku"),
        ("Picture or animation", "Obraz lub animacja"), ("How it fits", "Dopasowanie"),
        ("Fills the bar|In its own size, repeated|As high as the bar, repeated|As high as the bar, once|Stretched", "Wypełnia pasek|Własny rozmiar, powtarzany|Wysokość paska, powtarzany|Wysokość paska, raz|Rozciągnięty"),
        ("Part that shows, or place", "Widoczna część lub miejsce"), ("Picture strength", "Widoczność obrazu"), ("Animation speed", "Szybkość animacji"), ("Picture slides along", "Przesuwanie obrazu"),
        ("Darken the picture", "Przyciemnienie obrazu"), ("Blur the picture", "Rozmycie obrazu"), ("Colours of the picture", "Kolory obrazu"), ("Its own|Grey|Highlight colour", "Własne|Szarości|Kolor akcentu"),
        ("Drawing on the bar", "Rysunek na pasku"), ("Drawing on a longer or shorter bar", "Rysunek na pasku innej długości"), ("Keeps its shape|Is stretched", "Zachowuje kształt|Rozciąga się"),
        ("Place of the drawing", "Miejsce rysunku"), ("Drawing strength", "Widoczność rysunku"),
        ("Icon size", "Rozmiar ikon"), ("Button width", "Szerokość przycisku"), ("Space between buttons", "Odstęp między przyciskami"), ("Space around buttons", "Odstęp wokół przycisków"), ("Window titles", "Tytuły okien"),
        ("Titles show", "Tytuły pokazują"), ("Window title|Name of the app", "Tytuł okna|Nazwę aplikacji"), ("Titles on", "Tytuły na"), ("All windows|The one in use", "Wszystkich oknach|Używanym oknie"), ("Width with title", "Szerokość z tytułem"),
        ("Show the windows of every monitor", "Pokazuj okna ze wszystkich monitorów"), ("Show pinned apps that are not open", "Pokazuj przypięte aplikacje, które nie są otwarte"),
        ("Icons", "Ikony"), ("As they are|Grey|One colour|Grey until the mouse comes", "Bez zmian|Szare|Jednokolorowe|Szare, dopóki nie ma myszy"), ("Icon colour", "Kolor ikon"), ("Fade minimized windows", "Przygaszaj zminimalizowane okna"),
        ("Unread messages as", "Nieprzeczytane jako"), ("Number|Dot|Nothing", "Liczba|Kropka|Nic"), ("Progress of copies and downloads", "Postęp kopiowania i pobierania"),
        ("Several windows show", "Kilka okien oznacza"), ("A second mark|A mark for each|Their number|Nothing", "Drugi znacznik|Znacznik dla każdego|Ich liczba|Nic"),
        ("Order of windows without a pin", "Kolejność nieprzypiętych"), ("As they were opened|Newest first|By the name of the app", "Według otwarcia|Najnowsze pierwsze|Według nazwy aplikacji"),
        ("Never show these (one.exe; two.exe)", "Nigdy nie pokazuj (a.exe; b.exe)"), ("Every button has a background", "Każdy przycisk ma tło"), ("Picture on the buttons", "Obraz na przyciskach"),
        ("Picture on", "Obraz na"), ("The window in use|Open apps|All apps", "Używanym oknie|Otwartych aplikacjach|Wszystkich aplikacjach"), ("Picture on a button", "Obraz na przycisku"), ("Fills it|Is stretched", "Wypełnia go|Rozciąga się"),
        ("Box around each app", "Ramka wokół aplikacji"), ("None|Filled|Outline|Filled with an outline|Glass|Raised|Neon|Corners only", "Brak|Wypełniona|Obrys|Wypełniona z obrysem|Szkło|Wypukła|Neon|Tylko rogi"),
        ("Around", "Wokół"), ("Every app|Open apps|The app in use", "Każdej aplikacji|Otwartych aplikacji|Używanej aplikacji"), ("Shape", "Kształt"),
        ("Round corners|Square|Pill|Cut corners|Slanted|Tab", "Zaokrąglone rogi|Prostokąt|Pigułka|Ścięte rogi|Pochylony|Karta"), ("Space around the box", "Odstęp wokół ramki"),
        ("Colour", "Kolor"), ("My choice|From the app's icon", "Mój wybór|Z ikony aplikacji"), ("Box colour", "Kolor ramki"), ("Colour of the app in use", "Kolor używanej aplikacji"), ("Fill strength", "Siła wypełnienia"),
        ("Line thickness", "Grubość linii"), ("Line colour", "Kolor linii"), ("Shadow below", "Cień pod spodem"),
        ("Under the mouse", "Pod myszą"), ("Highlight|Grow|Lift|Nothing|Grow with the neighbours|A light that follows the mouse", "Podświetlenie|Powiększenie|Uniesienie|Nic|Powiększenie z sąsiadami|Światło podążające za myszą"),
        ("Grow by", "Powiększenie o"), ("Smooth movement", "Płynny ruch"), ("Highlight colour", "Kolor podświetlenia"), ("Highlight the window in use", "Podświetlaj używane okno"), ("Window in use", "Używane okno"),
        ("App that wants attention", "Aplikacja, która prosi o uwagę"), ("Mark at open apps", "Znacznik otwartych aplikacji"), ("Line|Dot|Full width|Frame|None", "Linia|Kropka|Pełna szerokość|Ramka|Brak"),
        ("Mark position", "Położenie znacznika"), ("Screen side|Desktop side", "Od krawędzi|Od pulpitu"), ("Mark thickness", "Grubość znacznika"), ("Mark length", "Długość znacznika"), ("Mark colour", "Kolor znacznika"),
        ("Behind the buttons", "Za przyciskami"),
        ("Nothing|Flowing colours|Northern lights|Waves|Stars|Snow|Rain|Fireflies|Lava|Neon grid|Falling code|Dances to the sound|Fire|Bubbles",
         "Nic|Płynące kolory|Zorza polarna|Fale|Gwiazdy|Śnieg|Deszcz|Świetliki|Lawa|Neonowa siatka|Spadający kod|Tańczy do dźwięku|Ogień|Bąbelki"),
        ("First colour", "Pierwszy kolor"), ("Light along the edge", "Światło wzdłuż krawędzi"), ("None|Runs round|Breathes|Rainbow", "Brak|Krąży|Oddycha|Tęcza"), ("Its colour", "Jego kolor"), ("Its colour ", "Jego kolor"),
        ("Follows the mouse", "Podąża za myszą"),
        ("Nothing|Light|Comet|Water|Sparks|Grass|Dots|Columns|Lightning|Fire|Bubbles|Colours the whole bar|Rusty the cat|Kumek the frog|Rusty and Kumek", "Nic|Światło|Kometa|Woda|Iskry|Trawa|Kropki|Słupki|Pioruny|Ogień|Bąbelki|Koloruje cały pasek|Kot Rusty|Żaba Kumek|Rusty i Kumek"),
        ("Its colours", "Jego kolory"), ("One colour|Change along the bar|Change as the mouse moves", "Jeden kolor|Zmienne wzdłuż paska|Zmienne z ruchem myszy"), ("Its size", "Jego rozmiar"), ("Its strength", "Jego siła"),
        ("How long its trail stays", "Jak długo zostaje ślad"), ("A click on empty space", "Kliknięcie pustego miejsca"),
        ("Nothing|Ripple|Sparks|Confetti|Wave along the bar|Lightning|Water|Bouncing balls|Pixels|Hearts|Ink|Whirl|Another one every time",
         "Nic|Krąg|Iskry|Konfetti|Fala wzdłuż paska|Piorun|Woda|Skaczące piłki|Piksele|Serca|Atrament|Wir|Za każdym razem inne"),
        ("Colours of the click", "Kolory kliknięcia"), ("The accent colour|Two of your own|All colours", "Kolor akcentu|Dwa własne|Wszystkie kolory"), ("The click's first colour", "Pierwszy kolor kliknięcia"), ("The click's second colour", "Drugi kolor kliknięcia"),
        ("Size of the click", "Rozmiar kliknięcia"), ("Speed of the click", "Szybkość kliknięcia"), ("Buttons hop when it reaches them", "Przyciski podskakują, gdy je dosięgnie"), ("Clicks on buttons do it too", "Także przy kliknięciu przycisków"),
        ("Speed", "Szybkość"), ("It reacts to the mouse", "Reaguje na mysz"), ("Stand still during games and full-screen video", "Bez ruchu podczas gier i filmów"), ("Stand still on battery", "Bez ruchu na baterii"),
        ("Buttons move", "Ruch przycisków"), ("As Windows|Quickly|Calmly|Like on springs|Not at all", "Jak Windows|Szybki|Spokojny|Jak na sprężynach|Żaden"), ("More than 120 pictures a second on faster monitors", "Ponad 120 klatek na sekundę na szybkich monitorach"),
        ("New buttons", "Nowe przyciski"), ("Grow|Rise from the edge|Fade in|Pop up|Are just there", "Rosną|Wysuwają się z krawędzi|Pojawiają się płynnie|Wyskakują|Po prostu są"),
        ("While an app starts", "Gdy aplikacja się uruchamia"), ("Its icon bounces|Its icon pulses|A light runs round it|Nothing", "Ikona podskakuje|Ikona pulsuje|Krąży wokół niej światło|Nic"),
        ("An app that wants attention", "Aplikacja prosi o uwagę"), ("Colour only|Pulses|Hops|Shakes", "Tylko kolor|Pulsuje|Podskakuje|Trzęsie się"), ("A click", "Kliknięcie"),
        ("Presses the icon|Makes a ripple|Shows nothing", "Wciska ikonę|Tworzy krąg|Nic nie pokazuje"), ("The mark glides to the window in use", "Znacznik przesuwa się do używanego okna"),
        ("The Start button moves under the mouse", "Przycisk Start rusza się pod myszą"), ("The digits of the clock roll", "Cyfry zegara się przewijają"),
        ("Time", "Godzina"), ("Hours", "Format godziny"), ("As Windows|24|12", "Jak Windows|24|12"), ("Seconds", "Sekundy"), ("Date", "Data"), ("Date style", "Styl daty"), ("Short|Long|2026-12-24|Own", "Krótki|Długi|2026-12-24|Własny"),
        ("Own style (d, MMM, yyyy)", "Własny styl (d, MMM, yyyy)"), ("On one line", "W jednej linii"), ("Date before the time", "Data przed godziną"), ("Text size", "Rozmiar tekstu"), ("Align", "Wyrównanie"), ("Right|Centre|Left", "Prawo|Środek|Lewo"),
        ("The clock opens", "Zegar otwiera"), ("What fits the monitor|Windows' notifications|A calendar", "To, co pasuje do monitora|Powiadomienia Windows|Kalendarz"),
        ("Look", "Wygląd"), ("Squares|Circle|Dots|Lines|Text|Picture", "Kwadraty|Koło|Kropki|Linie|Tekst|Obraz"),
        ("Tray icon size", "Rozmiar ikon zasobnika"), ("Space per icon", "Miejsce na ikonę"), ("Status icon size", "Rozmiar ikon stanu"), ("Battery", "Bateria"), ("Volume and battery as numbers", "Głośność i bateria jako liczby"),
        ("Status icons open", "Ikony stanu otwierają"), ("What fits the monitor|Windows' quick settings|A panel for sound and network", "To, co pasuje do monitora|Szybkie ustawienia Windows|Panel dźwięku i sieci"), ("Number on the bell", "Liczba na dzwonku"),
        ("Processor and memory as", "Procesor i pamięć jako"), ("Numbers|Bars|Graph", "Liczby|Słupki|Wykres"),
        ("First: text", "Pierwszy: tekst"), ("First: picture", "Pierwszy: obraz"), ("First: a click opens", "Pierwszy: kliknięcie otwiera"), ("Second: text", "Drugi: tekst"), ("Second: picture", "Drugi: obraz"), ("Second: a click opens", "Drugi: kliknięcie otwiera"),
        ("Third: text", "Trzeci: tekst"), ("Third: picture", "Trzeci: obraz"), ("Third: a click opens", "Trzeci: kliknięcie otwiera"), ("Text colour", "Kolor tekstu"), ("Show them as buttons", "Pokazuj je jako przyciski"),
        ("Preview of the window under the mouse", "Podgląd okna pod myszą"), ("Size of previews", "Rozmiar podglądów"), ("Small|Normal|Large|Very large", "Mały|Zwykły|Duży|Bardzo duży"), ("Preview after", "Podgląd po"), ("Names under the mouse", "Nazwy pod myszą"),
        ("Click on the window in use", "Kliknięcie używanego okna"), ("Minimizes it|Nothing", "Minimalizuje je|Nic"), ("Middle click on an app", "Środkowy klik na aplikacji"),
        ("Opens another window|Closes the window|Nothing|Minimizes the window|Moves it to the next monitor", "Otwiera kolejne okno|Zamyka okno|Nic|Minimalizuje okno|Przenosi na inny monitor"),
        ("Click on an app with several windows", "Klik aplikacji z kilkoma oknami"), ("Shows all of them|Goes to the next one|Goes to the one used last", "Pokazuje wszystkie|Idzie do następnego|Idzie do ostatniego"),
        ("Mouse wheel over the bar", "Kółko myszy nad paskiem"), ("Nothing|Volume|Next window|Shows or minimizes the window under it", "Nic|Głośność|Następne okno|Pokazuje i minimalizuje"),
        ("Double click on empty space", "Dwuklik pustego miejsca"), ("Middle click on empty space", "Środkowy klik pustego miejsca"),
        ("Nothing|Shows the desktop|Opens Task Manager|Opens the designer|Opens the settings|Opens Start|Locks the PC|Turns the screens off|Mutes the sound|Moves all windows to the next monitor|Minimizes the windows of its monitor|Moves the window in use to the next monitor",
         "Nic|Pokazuje pulpit|Otwiera Menedżera zadań|Otwiera projektanta|Otwiera ustawienia|Otwiera Start|Blokuje komputer|Wyłącza ekrany|Wycisza dźwięk|Przenosi okna na inny monitor|Minimalizuje okna monitora|Przenosi używane okno dalej"),
        ("Buttons cannot be dragged", "Przycisków nie można przeciągać"), ("Volume per step of the wheel", "Głośność na krok kółka"), ("2%|4%|10%", "2%|4%|10%"),
        ("Show desktop clears only its own monitor", "\u{201E}Pokaż pulpit\u{201D} tylko na swoim monitorze"), ("The Windows key opens Start", "Klawisz Windows otwiera Start"),
        ("Where the window in use is|Where the mouse is|On the main monitor", "Tam, gdzie używane okno|Tam, gdzie mysz|Na głównym monitorze"), ("Open files from the desktop on its monitor", "Pliki z pulpitu otwieraj na jego monitorze"),
        ("Windows return with this monitor", "Okna wracają razem z tym monitorem"),
        ("Font", "Czcionka"), ("Edge around texts", "Obwódka tekstów"), ("Over pictures|Always|Never", "Nad obrazami|Zawsze|Nigdy"), ("Text and symbols", "Tekst i symbole"), ("Accent", "Akcent"), ("Badges", "Znaczki"),
        ("Designs for single apps (one.exe=Neon grid)", "Motywy aplikacji (a.exe=Neon grid)"), ("Another design by itself", "Samoczynnie inny motyw"), ("Another design comes", "Inny motyw pojawia się"), ("Every day|A random one each time the PC starts", "Codziennie|Losowy przy każdym starcie komputera"), ("Off|Ready-made ones|My own ones|All of them", "Wyłączone|Gotowe|Moje własne|Wszystkie"),
        ("From", "Od"), ("Until", "Do"),

        // ---- names of ready-made designs and boxes; files keep the English ones
        ("The standard bar", "Standardowy pasek"), ("Centred icons, no titles", "Ikony na środku, bez tytułów"),
        ("Northern lights", "Zorza polarna"), ("Green curtains over a night sky", "Zielone zasłony na nocnym niebie"), ("Magnifying dock", "Dok z lupą"), ("Icons grow around the mouse", "Ikony rosną wokół myszy"),
        ("Neon grid", "Neonowa siatka"), ("Back to the eighties", "Powrót do lat osiemdziesiątych"), ("Equalizer", "Korektor dźwięku"), ("Moves with what you hear", "Rusza się z tym, co słyszysz"),
        ("Deep space", "Głęboki kosmos"), ("Stars, near and far", "Gwiazdy bliskie i dalekie"), ("Winter", "Zima"), ("It snows on the bar", "Na pasku pada śnieg"), ("Christmas Eve", "Wigilia"), ("Red, green, gold and snow", "Czerwień, zieleń, złoto i śnieg"),
        ("Lava lamp", "Lampa lawowa"), ("Slow, warm and round", "Powolna, ciepła i okrągła"), ("Campfire", "Ognisko"), ("Glowing embers", "Żarzące się węgle"), ("Aquarium", "Akwarium"), ("Bubbles on their way up", "Bąbelki płynące w górę"),
        ("Rainy night", "Deszczowa noc"), ("Calm, dark and wet", "Spokojna, ciemna i mokra"), ("Fireflies", "Świetliki"), ("A garden in summer", "Ogród latem"), ("Falling code", "Spadający kod"), ("Green letters on black", "Zielone litery na czerni"),
        ("Liquid colours", "Płynne kolory"), ("One colour runs into the next", "Jeden kolor przechodzi w drugi"), ("Seaside", "Nad morzem"), ("Light, with slow waves", "Jasny, z powolnymi falami"),
        ("Rainbow edge", "Tęczowa krawędź"), ("Black, with a ring of colours", "Czarny, z kolorową obwódką"), ("Meadow", "Łąka"), ("Grass grows where the mouse goes", "Trawa rośnie tam, gdzie mysz"),
        ("Storm", "Burza"), ("Lightning at the mouse, in the rain", "Pioruny przy myszy, w deszczu"), ("Cat on the bar", "Kot na pasku"), ("Rusty runs after the mouse, then sleeps", "Rusty goni mysz, a potem śpi"),
        ("Frog pond", "Żabi staw"), ("Kumek hops after the mouse and catches flies", "Kumek skacze za myszą i łapie muchy"), ("Best friends", "Najlepsi przyjaciele"), ("Rusty and Kumek, together", "Rusty i Kumek, razem"),
        ("Paint", "Farba"), ("Black, and the mouse colours it", "Czarny, a mysz go koloruje"), ("Square, full-width marks", "Kanciasty, szerokie znaczniki"), ("Classic", "Klasyczny"), ("Grey, raised, with titles", "Szary, wypukły, z tytułami"),
        ("Coloured boxes", "Kolorowe ramki"), ("Each app in the colour of its icon", "Każda aplikacja w kolorze ikony"), ("Tabs", "Karty"), ("Open apps as tabs with titles", "Otwarte aplikacje jako karty"),
        ("Dock", "Dok"), ("Floating, icons grow", "Unosi się, ikony rosną"), ("Top line", "Górna linia"), ("A slim bar at the top", "Wąski pasek u góry"), ("Islands", "Wyspy"), ("Floating and see-through", "Unoszą się, przezroczyste"),
        ("Glass", "Szkło"), ("Blurred and see-through", "Rozmyte i przezroczyste"), ("Quiet", "Cichy"), ("Grey icons, nothing extra", "Szare ikony, nic więcej"), ("Dark blue with bright edges", "Granat z jasnymi krawędziami"),
        ("Sunset", "Zachód słońca"), ("Warm colours", "Ciepłe kolory"), ("Paper", "Papier"), ("Light and round", "Jasny i zaokrąglony"), ("Big and clear", "Duży i czytelny"), ("Large icons and text", "Duże ikony i tekst"),
        ("Compact", "Kompaktowy"), ("Small, many windows fit", "Mały, mieści wiele okien"),
        ("No box", "Bez ramki"), ("Soft box", "Delikatna ramka"), ("Thin frame", "Cienki obrys"), ("Colour of the app", "Kolor aplikacji"), ("Pills", "Pigułki"), ("Colour pills", "Kolorowe pigułki"), ("Raised keys", "Wypukłe klawisze"),
        ("Corners", "Rogi"), ("Slanted", "Pochylone"), ("Cut corners", "Ścięte rogi"), ("Only the one in use", "Tylko używana"),
];
fn polish() -> &'static HashMap<WString, WString> {
    static T: OnceLock<HashMap<WString, WString>> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = HashMap::with_capacity(POLISH.len());
        for (english, other) in POLISH { t.entry(w(*english)).or_insert_with(|| w(*other)); } // as in C++ the first counts, if one is there twice
        t
    })
}

static g_chosen: AtomicI32 = AtomicI32::new(0); // 0 as Windows, 1 English, 2 Polish
static g_polish: AtomicBool = AtomicBool::new(false);
fn file() -> WString { dataDir() + "\\language.txt" }
pub fn languageChosen() -> i32 { g_chosen.load(Relaxed) }
fn chosenIn(t: &WString) -> i32 { if t.starts("pl") { 2 } else if t.starts("en") { 1 } else { 0 } }
/// language.txt of a copy, with only what we would write ourselves
pub fn languageText(t: &WString) -> &'static str { ["auto", "en", "pl"][chosenIn(t) as usize] }
pub fn languageLoad() { // from language.txt, or else the language of Windows
    let chosen = match readBytes(&file(), true) { Err(No::Busy) => languageChosen(), Ok(b) => chosenIn(&wide(&b)), _ => 0 };
    g_chosen.store(chosen, Relaxed);
    // Tests look for English texts, so with their own folder of settings only a choice counts.
    let polishNow = chosen == 2 || (chosen == 0 && unsafe { (GetUserDefaultUILanguage() & 0x3ff) as u32 == LANG_POLISH && GetEnvironmentVariableW(windows::core::w!("RUSTYBAR_HOME"), None) == 0 });
    g_polish.store(polishNow, Relaxed);
    if polishNow { polish(); }
}
pub fn languageChoose(n: i32) -> bool {
    if !writeText(file(), ["auto", "en", "pl"][max(0, min(n, 2)) as usize]) { return false; }
    languageLoad();
    true
}

pub fn dateLocale() -> Option<&'static str> { // None is null: the formats of Windows
    static FORMATS: OnceLock<WString> = OnceLock::new();
    let formats = FORMATS.get_or_init(|| { let mut n = [0u16; LOCALE_NAME_MAX_LENGTH as usize]; unsafe { GetUserDefaultLocaleName(&mut n); } WString::upTo0(&n) });
    let chosen = languageChosen();
    if chosen == 0 || formats.isAt(0, 2, if chosen == 2 { "pl" } else { "en" }) { return None; }
    Some(if chosen == 2 { "pl-PL" } else { "en-GB" })
}
pub fn tr(english: impl Ws) -> WString { // the English text itself when there is no other
    let english = english.ws();
    if !g_polish.load(Relaxed) { return english; }
    match polish().get(&english) { Some(t) => t.clone(), None => english }
}
pub fn tr1(english: impl Ws, a: impl Ws) -> WString { tr2(english, a, "") } // tr(english, a): a goes where it says %1
pub fn tr2(english: impl Ws, a: impl Ws, b: impl Ws) -> WString { // tr(english, a, b): b where it says %2
    let (t, a, b) = (tr(english), a.ws(), b.ws());
    let mut out = WString::new();
    let mut p = 0;
    while p < t.size() {
        let next = t.get(p + 1).copied().unwrap_or(0);
        if t[p] == '%' as u16 && (next == '1' as u16 || next == '2' as u16) { p += 1; out += if next == '1' as u16 { &a } else { &b }; } else { out.push(t[p]); }
        p += 1;
    }
    out
}
pub fn trCount(n: i32, english: impl Ws) -> WString { // "%1 window|%1 windows"
    let mut form = if n == 1 { 0 } else if !g_polish.load(Relaxed) || (n % 10 >= 2 && n % 10 <= 4 && (n % 100 < 12 || n % 100 > 14)) { 1 } else { 2 };
    let mut all = tr(english);
    while form != 0 && all.findc('|', 0) != NPOS { all.erase(0, all.findc('|', 0) + 1); form -= 1; }
    tr1(all.substrn(0, all.findc('|', 0)), n.to_string())
}
pub fn trOnMonitor(label: impl Ws) -> WString { // "lewy monitor (główny)" becomes "Na lewym monitorze (głównym)"
    let label = label.ws();
    if !g_polish.load(Relaxed) { return w("On the ") + label; }
    let mut t = w("Na ");
    let mut i = 0;
    while i < label.size() {
        if label.isAt(i, 7, "monitor") { t += "monitorze"; i += 7; continue; }
        t.push(label[i]);
        if label[i] == 'y' as u16 && i + 1 < label.size() && (label[i + 1] == ' ' as u16 || label[i + 1] == ')' as u16) { t.push('m' as u16); }
        i += 1;
    }
    t
}

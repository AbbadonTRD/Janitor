import { language } from './index.svelte.ts';

/** What the picked apps of rules/apps.json are, by winget id. German, English, French, Italian. */
export const APPS: Record<string, readonly [de: string, en: string, fr: string, it: string]> = {
  'Mozilla.Firefox': ['Browser von Mozilla', 'Browser by Mozilla', 'Navigateur de Mozilla', 'Browser di Mozilla'],
  'Google.Chrome': ['Browser von Google', 'Browser by Google', 'Navigateur de Google', 'Browser di Google'],
  'Zen-Team.Zen-Browser': ['Ruhiger Browser, baut auf Firefox auf', 'Calm browser, built on Firefox', 'Navigateur épuré, basé sur Firefox', 'Browser essenziale, basato su Firefox'],
  'Brave.Brave': ['Browser mit eingebautem Werbeblocker', 'Browser with a built in ad blocker', 'Navigateur avec bloqueur de pubs intégré', 'Browser con blocco pubblicità integrato'],
  'Vivaldi.Vivaldi': ['Browser mit sehr vielen Einstellungen', 'Browser with a great many settings', 'Navigateur avec énormément de réglages', 'Browser con moltissime impostazioni'],
  'Discord.Discord': ['Sprachchat und Gruppen', 'Voice chat and groups', 'Discussion vocale et groupes', 'Chat vocale e gruppi'],
  'OpenWhisperSystems.Signal': ['Verschlüsselte Nachrichten', 'Encrypted messages', 'Messages chiffrés', 'Messaggi cifrati'],
  'Telegram.TelegramDesktop': ['Nachrichten und Kanäle', 'Messages and channels', 'Messages et canaux', 'Messaggi e canali'],
  'Zoom.Zoom': ['Videoanrufe', 'Video calls', 'Appels vidéo', 'Videochiamate'],
  'Mozilla.Thunderbird': ['Mail und Kalender', 'Mail and calendar', 'Mail et calendrier', 'Posta e calendario'],
  'VideoLAN.VLC': ['Spielt fast jedes Video ab', 'Plays almost any video', 'Lit presque toutes les vidéos', 'Riproduce quasi ogni video'],
  'Spotify.Spotify': ['Musik und Podcasts', 'Music and podcasts', 'Musique et podcasts', 'Musica e podcast'],
  'OBSProject.OBSStudio': ['Bildschirm aufnehmen und streamen', 'Record and stream your screen', "Enregistrer et diffuser l'écran", 'Registrare e trasmettere lo schermo'],
  'HandBrake.HandBrake': ['Videos umwandeln', 'Convert videos', 'Convertir des vidéos', 'Convertire video'],
  'Audacity.Audacity': ['Ton aufnehmen und schneiden', 'Record and edit audio', 'Enregistrer et monter du son', 'Registrare e modificare audio'],
  'GIMP.GIMP.3': ['Bilder bearbeiten', 'Edit images', 'Retoucher des images', 'Modificare immagini'],
  'BlenderFoundation.Blender': ['3D Modelle und Animation', '3D models and animation', 'Modèles 3D et animation', 'Modelli 3D e animazione'],
  'Valve.Steam': ['Spiele von Valve und vielen anderen', 'Games by Valve and many others', "Jeux de Valve et bien d'autres", 'Giochi di Valve e molti altri'],
  'EpicGames.EpicGamesLauncher': ['Spiele von Epic', 'Games by Epic', "Jeux d'Epic", 'Giochi di Epic'],
  'GOG.Galaxy': ['Spiele ohne Kopierschutz', 'Games without copy protection', 'Jeux sans protection anticopie', 'Giochi senza protezione anticopia'],
  'ElectronicArts.EADesktop': ['Spiele von EA', 'Games by EA', "Jeux d'EA", 'Giochi di EA'],
  'Ubisoft.Connect': ['Spiele von Ubisoft', 'Games by Ubisoft', "Jeux d'Ubisoft", 'Giochi di Ubisoft'],
  'TheDocumentFoundation.LibreOffice': ['Texte, Tabellen und Präsentationen', 'Documents, spreadsheets and slides', 'Textes, tableaux et présentations', 'Testi, tabelle e presentazioni'],
  'Obsidian.Obsidian': ['Notizen, die auf deinem PC bleiben', 'Notes that stay on your PC', 'Des notes qui restent sur ton PC', 'Note che restano sul tuo PC'],
  'Notepad++.Notepad++': ['Schneller Texteditor', 'Fast text editor', 'Éditeur de texte rapide', 'Editor di testo veloce'],
  'SumatraPDF.SumatraPDF': ['Kleiner, schneller PDF Leser', 'Small, fast PDF reader', 'Petit lecteur PDF rapide', 'Lettore PDF piccolo e veloce'],
  '7zip.7zip': ['Archive packen und entpacken', 'Pack and unpack archives', 'Compresser et extraire des archives', 'Creare ed estrarre archivi'],
  'Microsoft.PowerToys': ['Nützliche Extras für Windows', 'Useful extras for Windows', 'Des extras utiles pour Windows', 'Extra utili per Windows'],
  'voidtools.Everything': ['Findet jede Datei sofort', 'Finds any file instantly', 'Trouve chaque fichier aussitôt', 'Trova subito ogni file'],
  'ShareX.ShareX': ['Screenshots und Aufnahmen', 'Screenshots and recordings', 'Captures et enregistrements', 'Schermate e registrazioni'],
  'Bitwarden.Bitwarden': ['Passwörter auf allen Geräten', 'Passwords on all your devices', 'Mots de passe sur tous tes appareils', 'Password su tutti i dispositivi'],
  'KeePassXCTeam.KeePassXC': ['Passwörter nur auf deinem PC', 'Passwords only on your PC', 'Mots de passe sur ton PC uniquement', 'Password solo sul tuo PC'],
  'qBittorrent.qBittorrent': ['Torrents ohne Werbung', 'Torrents without ads', 'Torrents sans publicité', 'Torrent senza pubblicità'],
  'WinDirStat.WinDirStat': ['Zeigt, was den Speicher füllt', 'Shows what fills your storage', 'Montre ce qui remplit le disque', 'Mostra cosa riempie il disco'],
  'Rufus.Rufus': ['Macht USB Sticks startfähig', 'Makes USB sticks bootable', 'Crée des clés USB de démarrage', 'Rende avviabili le chiavette USB'],
  'Git.Git': ['Versionen von Code verwalten', 'Manage versions of code', 'Gérer les versions du code', 'Gestire le versioni del codice'],
  'Microsoft.VisualStudioCode': ['Editor für Code', 'Code editor', 'Éditeur de code', 'Editor di codice'],
  'OpenJS.NodeJS.LTS': ['JavaScript ausserhalb vom Browser', 'JavaScript outside the browser', 'JavaScript hors du navigateur', 'JavaScript fuori dal browser'],
  'Python.Python.3.14': ['Programmiersprache', 'Programming language', 'Langage de programmation', 'Linguaggio di programmazione'],
  'Docker.DockerDesktop': ['Programme in Containern', 'Programs in containers', 'Des programmes en conteneurs', 'Programmi in container'],
};

const PLACE = { de: 0, en: 1, fr: 2, it: 3 } as const;

/** One short line about an app, or nothing for the rest of the catalog. */
export const describe = (id: string): string | null => (Object.hasOwn(APPS, id) ? APPS[id]![PLACE[language()]] : null);

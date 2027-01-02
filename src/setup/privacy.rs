//! What the island looks at, saves and sends, in words. The settings window shows
//! this, and PRIVACY.md is written from it, so there's only one version of it.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Music,
    Microphone,
    Copy,
    Photo,
    Chat,
    Pc,
    History,
    Shelf,
    Folder,
    Update,
    Words,
    Globe,
    Shield,
    Lock,
}

pub struct Item {
    pub sign: Sign,
    pub title: &'static str,
    pub text: &'static str,
}

const fn item(sign: Sign, title: &'static str, text: &'static str) -> Item {
    Item { sign, title, text }
}

pub const INTRO: &str = "The island has no account, no ads and no tracking. Nothing about you or \
                         this PC is collected, and what it knows stays here, unless you save an encrypted \
                         backup to the cloud.";

/// Under the words above them.
pub const GROUPS: [(&str, &[Item]); 3] = [
    (
        "What it looks at",
        &[
            item(
                Sign::Music,
                "What’s playing",
                "Title, artist, cover and app, from Windows’ own media controls. While the bars \
                 move it also hears that app, or everything this PC plays if you choose that or \
                 Windows is too old to tell them apart. Never your microphone, and it keeps none \
                 of it. In Spotify’s window it uses the volume slider, and nothing else there.",
            ),
            item(
                Sign::Microphone,
                "Microphone and camera",
                "Which app is using them, from the list Windows keeps, and which apps have a \
                 microphone or a speaker open, to tell when you’re in a call. In Discord’s \
                 window it looks at the mute button, and nothing else there. The island only \
                 listens itself while you record a voice note, and never watches.",
            ),
            item(
                Sign::Copy,
                "What you copy",
                "Only to spot links and colours, if that’s switched on. None of it is saved, and \
                 what password managers mark as secret isn’t read. Only when you restore a backup, it \
                 looks there for your recovery key.",
            ),
            item(
                Sign::Words,
                "Notifications",
                "Only if you switch it on: what your other apps send you through Windows, with \
                 who it’s from and what it says, to show it on the island for a moment, and in a \
                 list for as long as Windows has it. None of that is saved, written to the log or \
                 sent anywhere. What you put off becomes a note. That and the names of apps you \
                 turned off are kept, encrypted.",
            ),
            item(
                Sign::Photo,
                "New screenshots",
                "The files in your screenshots folder, so new ones can go on the shelf, if that’s \
                 switched on. And when you pick a colour or copy text from it, a picture of the \
                 screen, which is gone right after. Windows reads the text on this PC.",
            ),
            item(
                Sign::Chat,
                "Claude Code, Codex, Copilot and your terminal",
                "Only once you connect them or use the island command: the folder, what they’re \
                 doing or want to do, their plan, what you ask and what they answer. That’s for \
                 the page of a chat, and forgotten when it leaves the island. Copilot doesn’t say \
                 what it answers, so that comes from the file where it keeps the chat. If what they answer \
                 shows there, also the branch its folder is on, and what Claude’s app calls the \
                 chat and its pull request, from the file where it keeps that chat. Unless you \
                 switch that off, also what the app asks below its last answer, from the same \
                 file, and whether the buttons for it are in its window. A click on one here \
                 presses it there.",
            ),
            item(
                Sign::Chat,
                "OBS",
                "Only if you connect it: how to reach it, with its password, from the settings \
                 OBS keeps on this PC. Then OBS says whether it records or streams, for how \
                 long, and where it saved the file. None of that is saved or leaves this PC, and \
                 the island changes nothing in OBS.",
            ),
            item(
                Sign::Folder,
                "Downloads",
                "The names and sizes of the files in your downloads folder, to show the ones on \
                 their way and the last few, with the site Windows noted for each. It never looks \
                 into them, nor into your browser. You can switch that off under Downloads.",
            ),
            item(
                Sign::Shelf,
                "Files on the shelf",
                "What’s in one, but only when you look at it up close or zip it. The island keeps \
                 nothing of what it showed, and never changes the file.",
            ),
            item(
                Sign::Pc,
                "Your PC",
                "The pointer, whether something fills the screen, which program that is or is in front if you use profiles, volume, what sound can come out of, brightness, batteries, how busy the processor, memory, drive and network are and which programs keep them busy, if you want to see that, \
                 Caps Lock and, while the island hides, whether a mouse button is down. Windows \
                 tells it when you press the keys that open it. It knows no other keys, except \
                 what you type while it’s open that way or you type into it.",
            ),
        ],
    ),
    (
        "What it saves, only on this PC",
        &[
            item(
                Sign::Lock,
                "Encrypted for you",
                "What’s about you is encrypted for your Windows account before it’s saved: the \
                 history, your notes and voice notes, your own events, what you listened to, the shelf, lyrics, \
                 covers and maps, and the places, repositories, apps and profiles in the \
                 settings. Another account, or someone with a copy of the files, can’t read it. \
                 A program you run yourself still could. Everything else you choose is plain \
                 text, and so is the log.",
            ),
            item(
                Sign::History,
                "The history",
                "The last 2000 times an app used the island, or as far back as you choose: which one, what it wanted, in which \
                 folder, and what came of it. Also a song now and then, and who used the \
                 microphone or camera. Commands are in it as they were asked, with any \
                 password in them. You can clear it, or switch it off under History.",
            ),
            item(
                Sign::Shelf,
                "Settings and shelf",
                "What you choose here, with the apps in your profiles, and where the files on the \
                 shelf are. The files \
                 themselves stay where they were.",
            ),
            item(
                Sign::Shelf,
                "Notes, calendars and your listening",
                "Your quick notes and reminders, until you tick them off, with the sound of your voice notes. Timers that run, until they end. The last 8 colours you \
                 picked. The links of your calendars, \
                 encrypted for your Windows account, but not what’s in them. What you add to the calendar yourself and your snippets, until you delete them. And only if you \
                 switch it on, which songs played on which day and for how long, for a month. \
                 If you switch wraps on, every play for 100 days: when it began, how long it \
                 went on, its title, artist and album, the colours of its cover and the app. \
                 What you copied, also pictures, is only kept while the island runs, and only if you switch that on. What you pin there stays until you take the pin off. What a password manager marks as secret is skipped.",
            ),
            item(
                Sign::Lock,
                "Backups",
                "Only when you save one: your settings, history, notes and voice notes, events, \
                 snippets, what you listened to and what you pinned, in one file where you want \
                 it. Files on the shelf, timers and the keys of connected apps aren’t in it. It’s encrypted \
                 with a recovery key made on this PC, which is kept here, encrypted for your \
                 Windows account. If you add a passkey, Windows asks your phone or security key for it, \
                 and the file says which one fits. The island sends the file nowhere, unless you \
                 save it to the cloud.",
            ),
            item(
                Sign::Folder,
                "Elsewhere",
                "The lyrics of songs you played with their times, for 30 days, songs whose lyrics you made earlier or later, and covers and artists from the internet, for a day, unless you switch that off. Pictures you convert with bmux, zips you make and an update on its way, in your local app data. Those pictures and zips stay there while they’re on the shelf, and for at least a week. \
                 One entry to start with Windows. If the island ever has to stop, the reason and \
                 the time are written to island.log, which stays there. If you switch the detailed log on, so is what it does and why, how you set it up, and which of the sites on this page answered. Never what you wrote, heard or were told. And if you connect Claude Code, Codex or Copilot, its \
                 hooks in their settings, next to a copy of how those were.",
            ),
        ],
    ),
    (
        "What goes over the internet, always with HTTPS",
        &[
            item(
                Sign::Update,
                "Updates",
                "Once a day the island asks github.com over HTTPS for the newest version, and \
                 gets it from there. GitHub sees your IP address, as any site does, and nothing \
                 about you or your PC. Its signature is checked before it’s installed. Choose \
                 Never look under Updates, and it only asks when you click. The version from \
                 the Microsoft Store doesn’t ask at all, as the Store updates it.",
            ),
            item(
                Sign::Words,
                "Genius",
                "Only when you click its button: the song’s title and artist go to genius.com \
                 over HTTPS, once to see whether there’s a page for it, and then in your browser.",
            ),
            item(
                Sign::Words,
                "Lyrics",
                "Only if you put them on the island, or while the big player is open: the title \
                 of the song, who sings it and how long it is go to lrclib.net over HTTPS, and to clashgram.org, where Lastwave \
                 Lyrics lives, to see who has more of them. Nothing else \
                 goes along, but both see your IP address, as any site does. You can choose only \
                 one of them under Sources. The words stay on this PC for 30 days, unless you switch \
                 that off.",
            ),
            item(
                Sign::Words,
                "Pages of songs, albums and artists",
                "Only when you open one: the title and who sings it go to api.deezer.com over \
                 HTTPS, and pictures come from dzcdn.net, which is Deezer’s. Names go to \
                 en.wikipedia.org for a description. From kworb.net the island gets lists of \
                 streams on Spotify, which shows it whose songs you look at. All three see your \
                 IP address, as any site does. Only the pictures are kept, for a day, and each page \
                 links to where it’s from.",
            ),
            item(
                Sign::Words,
                "Pictures in your wraps",
                "Only if you switched wraps on, and only when you open one: the titles of your top \
                 five songs, a song of each of your top five artists, and who sings them go to \
                 api.deezer.com over HTTPS, and the pictures come from dzcdn.net, which is \
                 Deezer’s. How often you played them isn’t sent, but they see your IP address, as \
                 any site does. You can switch that off under Wraps.",
            ),
            item(
                Sign::Words,
                "The next song",
                "Only if you turn it on, and at most a few times for each song. Once you connect \
                 Spotify, the island asks api.spotify.com what’s next, and its cover comes from \
                 scdn.co, which is Spotify’s. You allow that in your browser, at \
                 accounts.spotify.com, for the island’s app there or one of your own. It \
                 lets the island see what plays, and with the like button on also your liked \
                 songs and playlists, and change them. The key for it stays on this PC, encrypted \
                 for your Windows account, and Disconnect deletes it. Without Spotify, while an \
                 album plays in order, the name of that album and of its artist go to \
                 api.deezer.com, but not which song plays. All of that uses HTTPS, and they see \
                 your IP address, as any site does.",
            ),
            item(
                Sign::Words,
                "Likes and playlists",
                "Only with Spotify connected and the like button on: once you open the player, the \
                 island asks api.spotify.com whether you like the song that plays. If you like it \
                 or take that back there, or add it to a playlist, that goes to Spotify too. The \
                 names of your playlists only come when you want to add a song to one, and none of \
                 it is kept on this PC. All of that uses HTTPS, and Spotify sees your IP address, \
                 as any site does.",
            ),
            item(
                Sign::Globe,
                "Weather",
                "Only if you turn it on: the places you chose go to api.open-meteo.com over HTTPS, \
                 as two numbers without their names, and the same to \
                 air-quality-api.open-meteo.com, unless you switch the air quality off. Where you are comes from Windows, if you let \
                 it. Your PC looks up the town itself, and only the middle of that town is sent. \
                 With Precise it’s where you are to about a kilometre. The island never saves \
                 where that was. Open-Meteo sees your IP address, as any site does. Towns you \
                 look for are found in a list on your PC.",
            ),
            item(
                Sign::Globe,
                "Currencies",
                "Only when you type money to turn into other money in the quick bar, such as 20 \
                 usd in eur: the list with the rates of the day comes from www.ecb.europa.eu \
                 over HTTPS. It’s the same for everyone, so the European Central Bank doesn’t \
                 see what you typed, only your IP address, as any site does. The list is gone \
                 once the island quits, and you can switch this off under Quick bar and tools.",
            ),
            item(
                Sign::Globe,
                "Calendars",
                "Only if you add one: the island asks the site its link leads to for it every \
                 15 minutes, over HTTPS. That site sees your IP address, and that someone reads \
                 this calendar. Your events, with their notes, places and guests, stay on this \
                 PC and are gone once the island quits. What you add yourself never leaves it, \
                 unless you connect Google Calendar. \
                 Join opens the link of the meeting in your browser, or in the app for it. The pen \
                 opens an event at Google or Outlook in your browser, so you can change it there.",
            ),
            item(
                Sign::Globe,
                "Google Calendar",
                "Only if you connect it: every 5 minutes, and after you change something, the \
                 island asks www.googleapis.com for what’s in the calendars that are ticked \
                 there, up to three years back. What you add, change or delete goes to Google \
                 too. You can keep new events on this PC \
                 instead. You sign in at accounts.google.com in your browser, and the island \
                 never sees your password. Google lets it see and change the events of all your \
                 calendars, but it only changes events in the main one. Your events are gone once \
                 the island quits. The key for it is encrypted for your Windows account and swapped at \
                 oauth2.googleapis.com every hour. Disconnect deletes it, here and at Google. All \
                 of that uses HTTPS, and Google sees your IP address, as any site does.",
            ),
            item(
                Sign::Globe,
                "Outlook and To Do",
                "Only if you connect them: every 5 minutes the island asks graph.microsoft.com \
                 for the events of your calendars, up to three years back, and for your open \
                 tasks. It can’t change your calendar. When you tick off a task, it tells \
                 Microsoft that it’s done. You sign in at Microsoft in your browser, and the \
                 island never sees your password. Events and tasks are gone once the island \
                 quits. The key is encrypted for your Windows account and swapped at \
                 login.microsoftonline.com every hour. Disconnect deletes it here, and \
                 account.live.com/consent/Manage takes it back at Microsoft. All of that uses \
                 HTTPS, and Microsoft sees your IP address, as any site does.",
            ),
            item(
                Sign::Globe,
                "Twitch",
                "Only if you connect it: every two minutes the island asks api.twitch.tv who’s \
                 live of those you follow. It can’t do anything else there. You sign in at \
                 twitch.tv in your browser, and the island never sees your password. Who’s live \
                 is gone once the island quits. The key is encrypted for your Windows account \
                 and swapped at id.twitch.tv every hour. Disconnect deletes it here, and \
                 twitch.tv/settings/connections takes it back at Twitch. All of that uses HTTPS, \
                 and Twitch sees your IP address, as any site does.",
            ),
            item(
                Sign::Globe,
                "Once something is connected",
                "After you connect Spotify, Google Calendar, Outlook or Home Assistant, your browser goes \
                 on to islandapp.dev, which shows what you can do with it. That site learns which \
                 of them it was, but not who you are or what’s in your account. Vercel, who \
                 hosts it, sees your IP address, as any site does. Click Stay here on the page \
                 before, and it doesn’t open.",
            ),
            item(
                Sign::Globe,
                "Maps",
                "Only if you turn them on: once you look at an event with a place, pictures of \
                 that area come from tile.openstreetmap.org over HTTPS. OpenStreetMap sees your \
                 IP address and which area it is, but not the address or what the event is \
                 about. If your calendar only has an address, your PC looks up the town itself. \
                 The pictures stay on this PC for a week. A click on the button to open a place \
                 gives its address to the site you chose for that, in your browser.",
            ),
            item(
                Sign::Globe,
                "GitHub",
                "Only if you connect it: about once a minute the island asks api.github.com \
                 over HTTPS for the repositories you chose, with their pull requests, branches, \
                 checks, versions and issues, and who they’re from. When it starts it also \
                 looks through the names of their files for an icon, unless you switch that \
                 off. What changed in a commit, what people wrote about a pull request, what \
                 Actions did, and someone’s profile, it only asks for when you open it on the \
                 island, again every few seconds while checks still run there, and forgets once \
                 you close it. It changes nothing there unless you click Approve, Merge or Run failed \
                 jobs again. Pictures come from githubusercontent.com, \
                 which is GitHub’s, and stay for a day, unless you switch that off. Nothing \
                 else is kept. You sign in on github.com in your browser, and the island never \
                 sees your password. The key it gets is encrypted for your Windows account and \
                 swapped for a new one at github.com every few hours, and Disconnect deletes \
                 it. If it’s the one of GitHub’s command line, it isn’t saved at all. GitHub \
                 sees your IP address, as any site does.",
            ),
            item(
                Sign::Globe,
                "ntfy, Home Assistant and GitLab",
                "Only those you connect. From ntfy.sh, or the server in the address you copied, \
                 the island gets what’s sent to your topic. Home Assistant is looked for at the \
                 address you copied and at homeassistant.local. You sign in there in your \
                 browser, so the island never sees your password, and it gets the notifications \
                 and what has the label Island. For both, one line stays open. GitLab is asked \
                 for your to-do list every two minutes, at gitlab.com or your own, with the \
                 token you made. All of that uses HTTPS, except to something in your own network \
                 that has none. Each sees your IP address, as any site does. What they say is \
                 gone once the island quits. Their addresses and keys are encrypted for your \
                 Windows account, and Disconnect deletes them.",
            ),
            item(
                Sign::Globe,
                "Links",
                "A link you copied opens in your browser when you click its note, just as it is. \
                 The island doesn’t visit it. “Something’s wrong?” under Updates opens a page \
                 on GitHub in your browser with the island’s version filled in, and you decide \
                 what to send. A page on islandapp.dev can have a button that opens the island to \
                 connect an app. All it says is which app, and nothing happens before you click \
                 Connect on the island.",
            ),
            item(
                Sign::Lock,
                "Backups in the cloud",
                "Only if you save one, or switch on that it happens every day: the same encrypted \
                 backup goes to cloud.islandapp.dev, which runs at Cloudflare and keeps it in the EU. \
                 There’s no account. It’s found with a secret made from your recovery key, and \
                 with one from your passkey if you have one. The key itself is never sent, so \
                 nobody there can open it. Cloudflare sees your IP address, and it’s used to stop \
                 too many requests, but it isn’t kept with the backup. The newest one replaces the one \
                 before. It’s deleted when you choose that in the settings, or after a year without \
                 a new one. Delete all only clears this PC, so delete it from the cloud first.",
            ),
            item(
                Sign::Shield,
                "Nothing else",
                "The covers of what plays come from the player and icons from your apps. The island command reaches \
                 the island inside this PC, without any network, and other PCs can’t.",
            ),
        ],
    ),
];

/// The same for whoever reads it on GitHub.
pub fn page() -> String {
    let mut out =
        format!("# Privacy\n\n{INTRO}\n\nThe same is in the settings, under *Privacy*.\n");
    for (title, items) in GROUPS {
        out += &format!("\n## {title}\n\n");
        for i in items {
            out += &format!("- **{}**: {}\n", i.title, i.text);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// After a change here: UPDATE=1 cargo test the_page_says_the_same
    #[test]
    fn the_page_says_the_same() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/PRIVACY.md");
        if std::env::var_os("UPDATE").is_some() {
            std::fs::write(file, page()).unwrap();
        }
        let there = std::fs::read_to_string(file).unwrap().replace("\r\n", "\n");
        assert!(there == page(), "PRIVACY.md says something else");
    }

    #[test]
    fn what_goes_out_is_in_there() {
        let all = page();
        // every site the program itself talks to
        let next = ["api.spotify.com", "accounts.spotify.com", "scdn.co"];
        let stats = ["api.deezer.com", "dzcdn.net", "kworb.net", "en.wikipedia.org"];
        let others = [
            "air-quality-api.open-meteo.com",
            "github.com",
            "genius.com",
            "lrclib.net",
            "clashgram.org",
            "islandapp.dev",
            "cloud.islandapp.dev",
        ];
        let hub = ["api.github.com", "githubusercontent.com"];
        let google = ["www.googleapis.com", "accounts.google.com", "oauth2.googleapis.com"];
        for site in [
            crate::connect::microsoft::LOGIN,
            crate::connect::microsoft::GRAPH,
            crate::connect::twitch::API,
        ] {
            let host = site.strip_prefix("https://").and_then(|s| s.split('/').next());
            assert!(all.contains(host.unwrap()), "{site}");
        }
        for site in others.into_iter().chain(stats).chain(next).chain(hub).chain(google) {
            assert!(all.contains(site), "{site}");
        }
        for site in [crate::music::lyrics::LRCLIB, crate::music::lyrics::LASTWAVE] {
            assert!(site.starts_with("https://") && all.contains(&site[8..]));
        }
        for site in [crate::music::next::TOKENS, crate::music::next::QUEUE] {
            assert!(site.starts_with("https://"));
        }
        let bank =
            crate::desk::money::LIST.strip_prefix("https://").and_then(|l| l.split('/').next());
        assert!(all.contains(bank.unwrap()));
        assert!(crate::program::update::RELEASES.starts_with("https://"));
        assert!(crate::music::genius::search("a", "b").starts_with("https://genius.com/"));
    }
}

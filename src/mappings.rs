use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

const BUILTIN_GAMES: &[(&str, &str)] = &[
    // Valve & Source
    ("cs2.exe", "Counter-Strike 2"),
    ("csgo.exe", "Counter-Strike: Global Offensive"),
    ("dota2.exe", "Dota 2"),
    ("deadlock.exe", "Deadlock"),
    ("project8.exe", "Deadlock"),
    ("hl.exe", "Half-Life"),
    ("hl2.exe", "Half-Life 2"),
    ("bms.exe", "Black Mesa"),
    ("portal.exe", "Portal"),
    ("portal2.exe", "Portal 2"),
    ("left4dead.exe", "Left 4 Dead"),
    ("left4dead2.exe", "Left 4 Dead 2"),
    ("tf2.exe", "Team Fortress 2"),
    ("tf_win64.exe", "Team Fortress 2"),
    ("gmod.exe", "Garry's Mod"),

    // Ukrainian Games & Classics
    ("stalker2-win64-shipping.exe", "S.T.A.L.K.E.R. 2: Heart of Chornobyl"),
    ("s.t.a.l.k.e.r. 2.exe", "S.T.A.L.K.E.R. 2: Heart of Chornobyl"),
    ("xr_3da.exe", "S.T.A.L.K.E.R.: Shadow of Chernobyl"),
    ("xrengine.exe", "S.T.A.L.K.E.R.: Call of Pripyat"),
    ("metroexodus.exe", "Metro Exodus"),
    ("metro.exe", "Metro 2033 Redux"),
    ("cossacks.exe", "Cossacks 3"),
    ("ostriv.exe", "Ostriv"),

    // Riot Games
    ("valorant.exe", "VALORANT"),
    ("valorant-win64-shipping.exe", "VALORANT"),
    ("league of legends.exe", "League of Legends"),
    ("leagueclient.exe", "League of Legends"),
    ("leagueclientux.exe", "League of Legends"),
    ("tft.exe", "Teamfight Tactics"),
    ("lor.exe", "Legends of Runeterra"),
    ("2xko.exe", "2XKO"),

    // Competitive Shooters, Extraction & Battle Royale (2024-2026)
    ("fortniteclient-win64-shipping.exe", "Fortnite"),
    ("r5apex.exe", "Apex Legends"),
    ("r5apex_dx12.exe", "Apex Legends"),
    ("tslgame.exe", "PUBG: BATTLEGROUNDS"),
    ("pubg.exe", "PUBG: BATTLEGROUNDS"),
    ("overwatch.exe", "Overwatch 2"),
    ("marvel-win64-shipping.exe", "Marvel Rivals"),
    ("marvelrivals.exe", "Marvel Rivals"),
    ("discovery.exe", "THE FINALS"),
    ("thefinals.exe", "THE FINALS"),
    ("pioneer-win64-shipping.exe", "ARC Raiders"),
    ("arcraiders.exe", "ARC Raiders"),
    ("fragpunk.exe", "FragPunk"),
    ("deltaforceclient-win64-shipping.exe", "Delta Force"),
    ("uagame.exe", "Arena Breakout: Infinite"),
    ("strinova-win64-shipping.exe", "Strinova"),
    ("escapefromtarkov.exe", "Escape from Tarkov"),
    ("tarkov.exe", "Escape from Tarkov"),
    ("escapefromtarkovarena.exe", "Escape from Tarkov: Arena"),
    ("rainbowsix.exe", "Tom Clancy's Rainbow Six Siege"),
    ("rainbowsix_vulkan.exe", "Tom Clancy's Rainbow Six Siege"),
    ("rainbowsix_dx11.exe", "Tom Clancy's Rainbow Six Siege"),
    ("cod.exe", "Call of Duty: Warzone"),
    ("bo6.exe", "Call of Duty: Black Ops 6"),
    ("mw3.exe", "Call of Duty: Modern Warfare III"),
    ("huntgame.exe", "Hunt: Showdown 1896"),
    ("destiny2.exe", "Destiny 2"),
    ("warframe.x64.exe", "Warframe"),
    ("haloinfinite.exe", "Halo Infinite"),
    ("titanfall2.exe", "Titanfall 2"),
    ("bf2042.exe", "Battlefield 2042"),
    ("bfv.exe", "Battlefield V"),
    ("battlefieldv.exe", "Battlefield V"),
    ("bf1.exe", "Battlefield 1"),
    ("battlefield1.exe", "Battlefield 1"),
    ("bf4.exe", "Battlefield 4"),
    ("starwarsbattlefrontii.exe", "Star Wars Battlefront II"),
    ("helldivers2.exe", "HELLDIVERS 2"),
    ("payday3client-win64-shipping.exe", "PAYDAY 3"),
    ("payday2_win32_release.exe", "PAYDAY 2"),
    ("splitgate2.exe", "Splitgate 2"),
    ("quakechampions.exe", "Quake Champions"),
    ("supervive-win64-shipping.exe", "SUPERVIVE"),
    ("eternalreturn.exe", "Eternal Return"),
    ("hemisphere-win64-shipping.exe", "SMITE 2"),
    ("smite2.exe", "SMITE 2"),
    ("smite.exe", "SMITE"),

    // Blizzard / Battle.net
    ("wow.exe", "World of Warcraft"),
    ("worldofwarcraft.exe", "World of Warcraft"),
    ("wowclassic.exe", "World of Warcraft"),
    ("diablo iv.exe", "Diablo IV"),
    ("diabloiv.exe", "Diablo IV"),
    ("d2r.exe", "Diablo II: Resurrected"),
    ("diablo iii64.exe", "Diablo III"),
    ("hearthstone.exe", "Hearthstone"),
    ("sc2_x64.exe", "StarCraft II"),
    ("starcraft.exe", "StarCraft II"),
    ("warcraft iii.exe", "Warcraft III"),
    ("heroesofthestorm_x64.exe", "Heroes of the Storm"),

    // Action RPGs, Open World & Major 2024-2026 Releases
    ("kingdomcome.exe", "Kingdom Come: Deliverance II"),
    ("kcd2.exe", "Kingdom Come: Deliverance II"),
    ("monsterhunterwilds.exe", "Monster Hunter Wilds"),
    ("monsterhunterworld.exe", "Monster Hunter: World"),
    ("monsterhunterrise.exe", "Monster Hunter Rise"),
    ("sandfall-win64-shipping.exe", "Clair Obscur: Expedition 33"),
    ("expedition33.exe", "Clair Obscur: Expedition 33"),
    ("splitfiction.exe", "Split Fiction"),
    ("ittakestwo.exe", "It Takes Two"),
    ("awayout.exe", "A Way Out"),
    ("avowed-win64-shipping.exe", "Avowed"),
    ("pathofexile2_x64.exe", "Path of Exile 2"),
    ("pathofexile_x64steam.exe", "Path of Exile 2"),
    ("poe2.exe", "Path of Exile 2"),
    ("pathofexile.exe", "Path of Exile"),
    ("pathofexile_x64.exe", "Path of Exile"),
    ("last epoch.exe", "Last Epoch"),
    ("grimdawn.exe", "Grim Dawn"),
    ("bg3.exe", "Baldur's Gate 3"),
    ("bg3_dx11.exe", "Baldur's Gate 3"),
    ("cyberpunk2077.exe", "Cyberpunk 2077"),
    ("witcher3.exe", "The Witcher 3: Wild Hunt"),
    ("eldenring.exe", "Elden Ring"),
    ("nightreign.exe", "Elden Ring Nightreign"),
    ("armoredcore6.exe", "ARMORED CORE VI FIRES OF RUBICON"),
    ("darksoulsiii.exe", "Dark Souls III"),
    ("dark souls iii.exe", "Dark Souls III"),
    ("darksoulsremastered.exe", "Dark Souls: Remastered"),
    ("sekiro.exe", "Sekiro: Shadows Die Twice"),
    ("lop-win64-shipping.exe", "Lies of P"),
    ("b1-win64-shipping.exe", "Black Myth: Wukong"),
    ("blackmythwukong.exe", "Black Myth: Wukong"),
    ("ghostoftsushima.exe", "Ghost of Tsushima"),
    ("gow.exe", "God of War"),
    ("gowr.exe", "God of War Ragnarök"),
    ("gta5.exe", "Grand Theft Auto V"),
    ("gta5_enhanced.exe", "Grand Theft Auto V"),
    ("playgta5.exe", "Grand Theft Auto V"),
    ("fivem.exe", "Grand Theft Auto V"),
    ("ragemp_v.exe", "Grand Theft Auto V"),
    ("gta_sa.exe", "Grand Theft Auto: San Andreas"),
    ("rdr2.exe", "Red Dead Redemption 2"),
    ("rdr.exe", "Red Dead Redemption"),
    ("hogwartslegacy.exe", "Hogwarts Legacy"),
    ("starfield.exe", "Starfield"),
    ("fallout4.exe", "Fallout 4"),
    ("falloutnv.exe", "Fallout: New Vegas"),
    ("skyrimse.exe", "The Elder Scrolls V: Skyrim Special Edition"),
    ("tesv.exe", "The Elder Scrolls V: Skyrim"),
    ("dd2.exe", "Dragon's Dogma 2"),
    ("metaphor.exe", "Metaphor: ReFantazio"),
    ("p5r.exe", "Persona 5 Royal"),
    ("p3r.exe", "Persona 3 Reload"),
    ("ffxiv_dx11.exe", "Final Fantasy XIV Online"),
    ("ffxvi.exe", "Final Fantasy XVI"),
    ("ff7rebirth_.exe", "Final Fantasy VII Rebirth"),
    ("warhammer 40000 space marine 2 - retail.exe", "Warhammer 40,000: Space Marine 2"),
    ("spacemarine2.exe", "Warhammer 40,000: Space Marine 2"),
    ("darktide.exe", "Warhammer 40,000: Darktide"),
    ("thegreatcircle.exe", "Indiana Jones and the Great Circle"),
    ("sh2-win64-shipping.exe", "Silent Hill 2"),
    ("re4.exe", "Resident Evil 4"),
    ("re8.exe", "Resident Evil Village"),
    ("re2.exe", "Resident Evil 2"),
    ("alanwake2.exe", "Alan Wake 2"),
    ("control_dx12.exe", "Control"),
    ("dyinglightgame_x64_rwdi.exe", "Dying Light 2: Stay Human"),
    ("dyinglightgame.exe", "Dying Light"),
    ("deadisland-win64-shipping.exe", "Dead Island 2"),
    ("subnautica.exe", "Subnautica"),
    ("nms.exe", "No Man's Sky"),
    ("starcitizen.exe", "Star Citizen"),
    ("elitedangerous64.exe", "Elite Dangerous"),
    ("sotgame.exe", "Sea of Thieves"),
    ("fsd-win64-shipping.exe", "Deep Rock Galactic"),

    // MMORPGs
    ("gw2-64.exe", "Guild Wars 2"),
    ("eso64.exe", "The Elder Scrolls Online"),
    ("tl.exe", "THRONE AND LIBERTY"),
    ("lostark.exe", "Lost Ark"),
    ("blackdesert64.exe", "Black Desert"),
    ("albion-online.exe", "Albion Online"),
    ("exefile.exe", "EVE Online"),
    ("runelite.exe", "Old School RuneScape"),
    ("osclient.exe", "Old School RuneScape"),
    ("rs2client.exe", "RuneScape"),
    ("wot.exe", "World of Tanks"),
    ("worldoftanks.exe", "World of Tanks"),
    ("aces.exe", "War Thunder"),
    ("worldofwarships64.exe", "World of Warships"),

    // Gacha / Anime
    ("genshinimpact.exe", "Genshin Impact"),
    ("yuanshen.exe", "Genshin Impact"),
    ("starrail.exe", "Honkai: Star Rail"),
    ("honkaistarrail.exe", "Honkai: Star Rail"),
    ("zenlesszonezero.exe", "Zenless Zone Zero"),
    ("wutheringwaves.exe", "Wuthering Waves"),
    ("wuthering waves.exe", "Wuthering Waves"),
    ("infinitynikki.exe", "Infinity Nikki"),
    ("x6game-win64-shipping.exe", "Infinity Nikki"),

    // Survival, Sandbox, Co-op & Horror Hits
    ("minecraft.exe", "Minecraft"),
    ("minecraft.windows.exe", "Minecraft"),
    ("javaw.exe", "Minecraft"),
    ("robloxplayerbeta.exe", "Roblox"),
    ("rustclient.exe", "Rust"),
    ("rust.exe", "Rust"),
    ("dayz_x64.exe", "DayZ"),
    ("arkascended.exe", "ARK: Survival Ascended"),
    ("shootergame.exe", "ARK: Survival Evolved"),
    ("palworld-win64-shipping.exe", "Palworld"),
    ("enshrouded.exe", "Enshrouded"),
    ("valheim.exe", "Valheim"),
    ("vrising.exe", "V Rising"),
    ("sonsoftheforest.exe", "Sons Of The Forest"),
    ("theforest.exe", "The Forest"),
    ("projectzomboid64.exe", "Project Zomboid"),
    ("7daystodie.exe", "7 Days to Die"),
    ("dontstarve_steam_x64.exe", "Don't Starve Together"),
    ("scum.exe", "SCUM"),
    ("once_human.exe", "Once Human"),
    ("terraria.exe", "Terraria"),
    ("corekeeper.exe", "Core Keeper"),
    ("stardew valley.exe", "Stardew Valley"),
    ("vrchat.exe", "VRChat"),
    ("phasmophobia.exe", "Phasmophobia"),
    ("lethal company.exe", "Lethal Company"),
    ("content warning.exe", "Content Warning"),
    ("repo.exe", "R.E.P.O."),
    ("schedule i.exe", "Schedule I"),
    ("liar's bar.exe", "Liar's Bar"),
    ("buckshot roulette.exe", "Buckshot Roulette"),
    ("chainedtogether-win64-shipping.exe", "Chained Together"),
    ("lockdownprotocol-win64-shipping.exe", "Lockdown Protocol"),
    ("deadbydaylight-win64-shipping.exe", "Dead by Daylight"),
    ("totclient-win64-shipping.exe", "The Outlast Trials"),
    ("devour.exe", "DEVOUR"),
    ("demonologist-win64-shipping.exe", "Demonologist"),
    ("among us.exe", "Among Us"),
    ("goose goose duck.exe", "Goose Goose Duck"),
    ("fallguys_client_game.exe", "Fall Guys"),
    ("fallguys_client.exe", "Fall Guys"),
    ("partyanimals.exe", "Party Animals"),
    ("pummelparty.exe", "Pummel Party"),
    ("misidefull.exe", "MiSide"),
    ("miside.exe", "MiSide"),
    ("mouthwashing.exe", "Mouthwashing"),
    ("webfishing.exe", "WEBFISHING"),

    // Indie, Roguelikes, Rhythm & Platformers
    ("balatro.exe", "Balatro"),
    ("hades2.exe", "Hades II"),
    ("hades.exe", "Hades"),
    ("hollow_knight.exe", "Hollow Knight"),
    ("silksong.exe", "Hollow Knight: Silksong"),
    ("cuphead.exe", "Cuphead"),
    ("celeste.exe", "Celeste"),
    ("deadcells.exe", "Dead Cells"),
    ("isaac-ng.exe", "The Binding of Isaac: Repentance"),
    ("vampire_survivors.exe", "Vampire Survivors"),
    ("brotato.exe", "Brotato"),
    ("risk of rain 2.exe", "Risk of Rain 2"),
    ("slaythespire.exe", "Slay the Spire"),
    ("undertale.exe", "Undertale"),
    ("deltarune.exe", "DELTARUNE"),
    ("ultrakill.exe", "ULTRAKILL"),
    ("ninesols.exe", "Nine Sols"),
    ("animal well.exe", "ANIMAL WELL"),
    ("geometrydash.exe", "Geometry Dash"),
    ("osu!.exe", "osu!"),
    ("progressbar95.exe", "Progressbar95"),
    ("mtga.exe", "Magic: The Gathering"),
    ("masterduel.exe", "Yu-Gi-Oh! Master Duel"),
    ("snap.exe", "MARVEL SNAP"),

    // Strategy, Colony & Simulation
    ("factorio.exe", "Factorio"),
    ("factorygame-win64-shipping.exe", "Satisfactory"),
    ("satisfactory.exe", "Satisfactory"),
    ("dspgame.exe", "Dyson Sphere Program"),
    ("rimworldwin64.exe", "RimWorld"),
    ("manorlords-win64-shipping.exe", "Manor Lords"),
    ("frostpunk2-win64-shipping.exe", "Frostpunk 2"),
    ("civilizationvii.exe", "Sid Meier's Civilization VII"),
    ("civ7_win64_dx12.exe", "Sid Meier's Civilization VII"),
    ("civilizationvi.exe", "Sid Meier's Civilization VI"),
    ("civilizationvi_dx12.exe", "Sid Meier's Civilization VI"),
    ("cities2.exe", "Cities: Skylines II"),
    ("cities.exe", "Cities: Skylines"),
    ("hoi4.exe", "Hearts of Iron IV"),
    ("eu4.exe", "Europa Universalis IV"),
    ("ck3.exe", "Crusader Kings III"),
    ("crusaderkings3.exe", "Crusader Kings III"),
    ("stellaris.exe", "Stellaris"),
    ("victoria3.exe", "Victoria 3"),
    ("aoe2de_s.exe", "Age of Empires II: Definitive Edition"),
    ("reliccardinal.exe", "Age of Empires IV"),
    ("warhammer3.exe", "Total War: WARHAMMER III"),
    ("ts4_x64.exe", "The Sims 4"),
    ("sims4.exe", "The Sims 4"),
    ("inzoi-win64-shipping.exe", "inZOI"),
    ("inzoi.exe", "inZOI"),

    // Racing, Sports & Fighting
    ("eurotrucks2.exe", "Euro Truck Simulator 2"),
    ("amtrucks.exe", "American Truck Simulator"),
    ("farmingsimulator2025game.exe", "Farming Simulator 25"),
    ("farmingsimulator2022game.exe", "Farming Simulator 22"),
    ("beamng.drive.x64.exe", "BeamNG.drive"),
    ("acs.exe", "Assetto Corsa"),
    ("ac2-win64-shipping.exe", "Assetto Corsa Competizione"),
    ("assettocorsaevo.exe", "Assetto Corsa EVO"),
    ("forzahorizon5.exe", "Forza Horizon 5"),
    ("forza_steamworks_release_final.exe", "Forza Motorsport"),
    ("iracingsim64dx11.exe", "iRacing"),
    ("f1_24.exe", "F1 24"),
    ("dirtrally2.exe", "DiRT Rally 2.0"),
    ("snowrunner.exe", "SnowRunner"),
    ("rocketleague.exe", "Rocket League"),
    ("fc25.exe", "EA Sports FC 25"),
    ("fc24.exe", "EA Sports FC 24"),
    ("fifa23.exe", "FIFA 23"),
    ("nba2k25.exe", "NBA 2K25"),
    ("rematch.exe", "REMATCH"),
    ("polaristekken8-win64-shipping.exe", "TEKKEN 8"),
    ("tekken 8.exe", "TEKKEN 8"),
    ("streetfighter6.exe", "Street Fighter 6"),
    ("mk12.exe", "Mortal Kombat 1"),
    ("ggst-win64-shipping.exe", "Guilty Gear -Strive-"),
    ("brawlhalla.exe", "Brawlhalla"),
];

const BUILTIN_IGNORED: &[&str] = &[
    // Self (CezheGame)
    "cezhegame.exe",
    "cezhegame-rs.exe",
    "cezhegame_setup.exe",

    // Windows Shell & System Utilities
    "explorer.exe",
    "taskmgr.exe",
    "systemsettings.exe",
    "control.exe",
    "mmc.exe",
    "regedit.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "conhost.exe",
    "windowsterminal.exe",
    "wt.exe",
    "openconsole.exe",
    "notepad.exe",
    "wordpad.exe",
    "mspaint.exe",
    "snippingtool.exe",
    "screensketch.exe",
    "calc.exe",
    "calculatorapp.exe",
    "applicationframehost.exe",
    "searchapp.exe",
    "searchhost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "textinputhost.exe",
    "lockapp.exe",
    "smartscreen.exe",
    "svchost.exe",
    "runtimebroker.exe",
    "sihost.exe",
    "dwm.exe",
    "ctfmon.exe",
    "taskhostw.exe",
    "dllhost.exe",
    "rundll32.exe",
    "msiexec.exe",
    "consent.exe",
    "fontdrvhost.exe",
    "widgetservice.exe",
    "widgets.exe",
    "phoneexperiencehost.exe",
    "securityhealthsystray.exe",
    "securityhealthui.exe",
    "werfault.exe",
    "winver.exe",
    "charmap.exe",
    "magnify.exe",
    "osk.exe",
    "mstsc.exe",
    "resmon.exe",
    "perfmon.exe",
    "msinfo32.exe",
    "dxdiag.exe",
    "cleanmgr.exe",

    // Web Browsers
    "chrome.exe",
    "firefox.exe",
    "msedge.exe",
    "msedgewebview2.exe",
    "opera.exe",
    "opera_gx.exe",
    "brave.exe",
    "vivaldi.exe",
    "arc.exe",
    "zen.exe",
    "waterfox.exe",
    "librewolf.exe",
    "floorp.exe",
    "thorium.exe",
    "tor.exe",
    "yandex.exe",
    "browser.exe",
    "iexplore.exe",
    "safari.exe",

    // Messengers, Voice, Video & Mail
    "discord.exe",
    "discordptb.exe",
    "discordcanary.exe",
    "telegram.exe",
    "ayugram.exe",
    "64gram.exe",
    "kotatogram.exe",
    "unigram.exe",
    "viber.exe",
    "whatsapp.exe",
    "signal.exe",
    "slack.exe",
    "teams.exe",
    "ms-teams.exe",
    "zoom.exe",
    "skype.exe",
    "element.exe",
    "guilded.exe",
    "ts3client_win64.exe",
    "teamspeak.exe",
    "mumble.exe",
    "thunderbird.exe",
    "outlook.exe",
    "olk.exe",

    // Streaming, OBS, Audio, Capture & VTubing
    "obs64.exe",
    "obs32.exe",
    "obs.exe",
    "streamlabs obs.exe",
    "streamlabs desktop.exe",
    "xsplit.core.exe",
    "prism live studio.exe",
    "meldstudio.exe",
    "twitchstudio.exe",
    "twitch.exe",
    "streamer.bot.exe",
    "mixitup.exe",
    "sammi.exe",
    "chatterino.exe",
    "chatty.exe",
    "restreamchat.exe",
    "voicemeeter.exe",
    "voicemeeterpro.exe",
    "voicemeeter8.exe",
    "voicemeeter8x64.exe",
    "elgato stream deck.exe",
    "streamdeck.exe",
    "wavelink.exe",
    "camhub.exe",
    "nvidia broadcast.exe",
    "nvcontainer.exe",
    "nvidia share.exe",
    "nvidia overlay.exe",
    "nvidia app.exe",
    "geforceexperience.exe",
    "vtube studio.exe",
    "vseeface.exe",
    "warudo.exe",
    "animaze.exe",
    "droidcamapp.exe",
    "iriunwebcam.exe",
    "manycam.exe",
    "bandicam.exe",
    "action.exe",
    "fraps.exe",
    "sharex.exe",
    "lightshot.exe",
    "flameshot.exe",
    "greenshot.exe",
    "gyazo.exe",

    // Game Launchers, Stores, Mod Managers & Overlays
    "steam.exe",
    "steamwebhelper.exe",
    "steamservice.exe",
    "epicgameslauncher.exe",
    "epicwebhelper.exe",
    "unrealcefsubprocess.exe",
    "battlenet.exe",
    "agent.exe",
    "galaxyclient.exe",
    "gog galaxy.exe",
    "eadesktop.exe",
    "ea desktop.exe",
    "eabackgroundservice.exe",
    "eaconnect_server.exe",
    "origin.exe",
    "ubisoftconnect.exe",
    "upc.exe",
    "uplay.exe",
    "riotclientservices.exe",
    "riotclientux.exe",
    "riot client.exe",
    "xboxapp.exe",
    "xboxpcapp.exe",
    "gamingservicesui.exe",
    "playnite.desktopapp.exe",
    "playnite.fullscreenapp.exe",
    "curseforge.exe",
    "overwolf.exe",
    "overwolfbrowser.exe",
    "vortex.exe",
    "modorganizer.exe",
    "r2modman.exe",
    "thunderstore.exe",
    "prismlauncher.exe",
    "multimc.exe",
    "tlauncher.exe",
    "hmcl.exe",
    "lunar client.exe",
    "badlion client.exe",
    "faceit.exe",
    "faceitclient.exe",
    "eseaclient.exe",
    "wegame.exe",
    "plariumplay.exe",
    "wargaminggamecenter.exe",
    "wgc.exe",
    "bsglauncher.exe",
    "rsi launcher.exe",
    "itch.exe",
    "amazon games.exe",
    "hoyoplay.exe",
    "hyp.exe",

    // Media, Music, Creative, Office & File Utilities
    "spotify.exe",
    "itunes.exe",
    "applemusic.exe",
    "musicbee.exe",
    "aimp.exe",
    "foobar2000.exe",
    "winamp.exe",
    "vlc.exe",
    "mpc-hc64.exe",
    "mpc-hc.exe",
    "mpc-be64.exe",
    "potplayermini64.exe",
    "potplayer.exe",
    "mpv.exe",
    "kmplayer.exe",
    "audacity.exe",
    "fl64.exe",
    "ableton live.exe",
    "reaper.exe",
    "photoshop.exe",
    "illustrator.exe",
    "afterfx.exe",
    "adobe premiere pro.exe",
    "premiere pro.exe",
    "resolve.exe",
    "capcut.exe",
    "vegas200.exe",
    "vegas210.exe",
    "blender.exe",
    "figma.exe",
    "canva.exe",
    "gimp-2.10.exe",
    "krita.exe",
    "paintdotnet.exe",
    "irfanview.exe",
    "xnviewmp.exe",
    "winrar.exe",
    "7zfm.exe",
    "peazip.exe",
    "totalcmd64.exe",
    "totalcmd.exe",
    "everything.exe",
    "qbittorrent.exe",
    "utorrent.exe",
    "transmission-qt.exe",
    "fdm.exe",
    "idman.exe",
    "winword.exe",
    "excel.exe",
    "powerpnt.exe",
    "onenote.exe",
    "soffice.bin",
    "acrobat.exe",
    "acrord32.exe",
    "sumatrapdf.exe",
    "foxitpdfreader.exe",
    "notion.exe",
    "obsidian.exe",
    "anydesk.exe",
    "teamviewer.exe",
    "rustdesk.exe",
    "parsec.exe",
    "moonlight.exe",
    "wallpaper32.exe",
    "wallpaper64.exe",
    "ui32.exe",
    "lively.exe",
    "translucenttb.exe",
    "eartrumpet.exe",
    "powertoys.exe",
    "powertoys.settings.exe",
    "autohotkey.exe",
    "autohotkey64.exe",

    // Hardware, Peripherals, RGB, Drivers & VPN
    "lghub.exe",
    "lghub_agent.exe",
    "razer synapse 3.exe",
    "razer central.exe",
    "razer synapse.exe",
    "razersynapse.exe",
    "icue.exe",
    "steelseriesgg.exe",
    "steelseriesggclient.exe",
    "armourycrate.exe",
    "armourycraterowservice.exe",
    "ngenuity.exe",
    "wootility.exe",
    "signalrgb.exe",
    "openrgb.exe",
    "msiafterburner.exe",
    "rtss.exe",
    "cleanmem.exe",
    "hwinfo64.exe",
    "hwmonitor.exe",
    "cpuz.exe",
    "gpuz.exe",
    "aida64.exe",
    "crystaldiskinfo.exe",
    "crystaldiskmark.exe",
    "radeonsoftware.exe",
    "amdrsserv.exe",
    "amd.exe",
    "intelgraphicscommandcenter.exe",
    "ds4windows.exe",
    "joytokey.exe",
    "rewasd.exe",
    "cloudflare warp.exe",
    "openvpn-gui.exe",
    "wireguard.exe",
    "nordvpn.exe",
    "protonvpn.exe",
    "surfshark.exe",
    "hamachi-2-ui.exe",
    "radmin vpn.exe",
    "zerotier_desktop_ui.exe",
    "tailscale-ipn.exe",
    "bitwarden.exe",
    "keepassxc.exe",
    "1password.exe",

    // Dev Tools & IDEs
    "code.exe",
    "cursor.exe",
    "windsurf.exe",
    "antigravity.exe",
    "zed.exe",
    "sublime_text.exe",
    "notepad++.exe",
    "devenv.exe",
    "rider64.exe",
    "idea64.exe",
    "pycharm64.exe",
    "webstorm64.exe",
    "clion64.exe",
    "goland64.exe",
    "rustrover64.exe",
    "studio64.exe",
    "git-bash.exe",
    "mintty.exe",
    "githubdesktop.exe",
    "fork.exe",
    "sourcetree.exe",
    "gitkraken.exe",
    "putty.exe",
    "winscp.exe",
    "filezilla.exe",
    "docker desktop.exe",
    "postman.exe",
    "insomnia.exe",
    "dbeaver.exe",
    "heidisql.exe",
    "virtualbox.exe",
    "vmware.exe",
    "python.exe",
    "pythonw.exe",
    "node.exe",
];

pub struct MappingManager {
    data_dir: PathBuf,
    default_mappings: HashMap<String, String>,
    default_ignored: HashSet<String>,
    self_exe_name: String,
    pub user_mappings: HashMap<String, String>,
    pub user_ignored: HashSet<String>,
}

impl MappingManager {
    pub fn new(data_dir: PathBuf) -> Self {
        let mut default_mappings = HashMap::new();
        for &(exe, game) in BUILTIN_GAMES {
            default_mappings.insert(exe.to_string(), game.to_string());
        }

        let mut default_ignored = HashSet::new();
        for &exe in BUILTIN_IGNORED {
            default_ignored.insert(exe.to_string());
        }

        let self_exe_name = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|f| f.to_string_lossy().to_lowercase()))
            .unwrap_or_else(|| "cezhegame-rs.exe".to_string());
        default_ignored.insert(self_exe_name.clone());

        let mut mgr = Self {
            data_dir,
            default_mappings,
            default_ignored,
            self_exe_name,
            user_mappings: HashMap::new(),
            user_ignored: HashSet::new(),
        };
        mgr.load();
        mgr
    }

    pub fn load(&mut self) {
        let maps_path = self.data_dir.join("mappings.json");
        if let Ok(content) = fs::read_to_string(&maps_path) {
            if let Ok(mut loaded) = serde_json::from_str::<HashMap<String, String>>(&content) {
                loaded.remove("cezhegame.exe");
                loaded.remove("cezhegame-rs.exe");
                loaded.remove(&self.self_exe_name);
                self.user_mappings = loaded;
            }
        }

        let ign_path = self.data_dir.join("ignored.json");
        if let Ok(content) = fs::read_to_string(&ign_path) {
            if let Ok(loaded) = serde_json::from_str::<Vec<String>>(&content) {
                self.user_ignored = loaded.into_iter().collect();
            }
        }
    }

    pub fn save(&self) {
        let _ = fs::create_dir_all(&self.data_dir);
        let maps_path = self.data_dir.join("mappings.json");
        if let Ok(json) = serde_json::to_string_pretty(&self.user_mappings) {
            let _ = fs::write(maps_path, json);
        }

        let ign_path = self.data_dir.join("ignored.json");
        let ign_vec: Vec<&String> = self.user_ignored.iter().collect();
        if let Ok(json) = serde_json::to_string_pretty(&ign_vec) {
            let _ = fs::write(ign_path, json);
        }
    }

    pub fn is_ignored(&self, exe: &str) -> bool {
        let lower = exe.to_lowercase();
        lower == self.self_exe_name
            || self.default_ignored.contains(&lower)
            || self.user_ignored.contains(&lower)
    }

    pub fn is_ignored_process(&self, exe: &str, exe_path: &str) -> bool {
        if self.is_ignored(exe) {
            return true;
        }
        let lower_exe = exe.to_lowercase();
        // Ignore common installer/updater/crash-reporter helper binaries
        if lower_exe.contains("unins000")
            || lower_exe.contains("crashhandler")
            || lower_exe.contains("crashreporter")
            || lower_exe.contains("cefsubprocess")
            || lower_exe.contains("webhelper")
            || lower_exe.ends_with("setup.exe")
            || lower_exe.ends_with("installer.exe")
            || lower_exe.ends_with("updater.exe")
        {
            return true;
        }

        // Ignore OS binaries inside C:\Windows\
        let norm_path = exe_path.replace('/', "\\").to_lowercase();
        if norm_path.contains(":\\windows\\") || norm_path.starts_with("\\windows\\") {
            return true;
        }

        false
    }

    pub fn get_game_name(&self, exe: &str) -> Option<String> {
        let lower = exe.to_lowercase();
        if let Some(name) = self.user_mappings.get(&lower) {
            return Some(name.clone());
        }
        self.default_mappings.get(&lower).cloned()
    }

    pub fn set_mapping(&mut self, exe: &str, game: &str) {
        let lower = exe.to_lowercase();
        if lower == "cezhegame.exe" || lower == "cezhegame-rs.exe" || lower == self.self_exe_name {
            return;
        }
        self.user_ignored.remove(&lower);
        self.user_mappings.insert(lower, game.to_string());
        self.save();
    }

    pub fn remove_mapping(&mut self, exe: &str) {
        self.user_mappings.remove(&exe.to_lowercase());
        self.save();
    }

    pub fn add_ignored(&mut self, exe: &str) {
        let lower = exe.to_lowercase();
        self.user_mappings.remove(&lower);
        self.user_ignored.insert(lower);
        self.save();
    }

    pub fn remove_ignored(&mut self, exe: &str) {
        self.user_ignored.remove(&exe.to_lowercase());
        self.save();
    }

    pub fn get_all_active_display(&self) -> Vec<(String, String, bool)> {
        let mut list = Vec::new();
        let mut seen = HashSet::new();

        for (exe, game) in &self.user_mappings {
            list.push((exe.clone(), game.clone(), true));
            seen.insert(exe.clone());
        }

        for (exe, game) in &self.default_mappings {
            if !seen.contains(exe) {
                list.push((exe.clone(), game.clone(), false));
            }
        }

        list.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
        list
    }

    pub fn get_all_ignored_display(&self) -> Vec<(String, bool)> {
        let mut list = Vec::new();
        let mut seen = HashSet::new();

        for exe in &self.user_ignored {
            list.push((exe.clone(), true));
            seen.insert(exe.clone());
        }

        for exe in &self.default_ignored {
            if !seen.contains(exe) {
                list.push((exe.clone(), false));
            }
        }

        // User-added exceptions first, then alphabetical
        list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        list
    }
}

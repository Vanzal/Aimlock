Aimlock 1.0.1
Recolour Deadlock's heroes, map, sky and hit sounds. Only the mods on Home, the Store, Hero skins, a mod's own page, Stats, the update checks and getting mod pictures need internet. Windows 10/11.

HOW TO USE
1. Close Deadlock.
2. Run Aimlock-Setup.exe, then open Aimlock from the Start menu. If you'd rather not install anything, run aimlock.exe by itself. Aimlock finds Deadlock through Steam. If it can't, open Settings and choose the Deadlock folder.
3. Pick your colours, map, sky, texture detail and sounds, or switch on comp mode.
4. Click Apply at the top, then Start Deadlock. Apply only shows while something has changed.
5. For a crosshair, design one on the Crosshair page and click Copy code. In Deadlock, open Settings, Game, Reticle and click "Paste & apply code".

GOOD TO KNOW
- The street is a sketch of your colours, not a game screenshot. The game will look different.
- Everything goes into one addon pack (pakNN_dir.vpk) in Deadlock's addons folder. The first free number is used, and other mods are never changed.
- If another mod changes the same files and has a lower pack number, its version shows instead of Aimlock's. Mods that remove cloth or simplify the map do this. The Mods library shows which ones, and you can move Aimlock's look above them there or turn them off.
- Remove pack (in Settings, under Your pack) deletes only Aimlock's own pack.
- If addons aren't switched on in gameinfo.gi, Aimlock adds the lines for them and keeps a copy as gameinfo.gi.aimlock-backup.
- If Deadlock stops with "Unable to read default keybindings configuration (user_keys_default)", click Start Deadlock in Aimlock. Aimlock 1.0.0 left out two lines in gameinfo.gi that Deadlock needs, and this adds them.
- The pack is built from your installed game files. After a Deadlock update, open Aimlock and apply again.
- Map themes also paint the practice maps and the winter snow.
- To colour everyone except a few heroes, pick a colour for all heroes, then click a hero and Reset. That hero keeps the game's look, in comp mode too. "Same as everyone" undoes it.
- Comp mode makes heroes solid in your colours, on a plain pale map with a black sky and no snow. "Heroes only" keeps the map's light and shadow. "Full" removes them too. Your own map and sky choices come back when you turn it off.
- Comp mode can't give each team its own colour, because the game uses the same files for both. Glass, effects, shops and objectives keep their normal look.
- Texture detail uses smaller copies of the game's textures. It helps most when your graphics card is short of memory, and may change little otherwise. Light makes a large pack, up to about 1.8 GB with heroes.
- Gun volume and the killing blow, body and headshot sounds change what you hear, for all heroes.
- The headshot sound also plays when you are the one hit in the head, because the game uses the same file.
- The crosshair isn't part of the pack. Apply and Remove pack don't change it.
- Settings are saved in %APPDATA%\Aimlock. The window keeps its working files in %LOCALAPPDATA%\Aimlock. Those are safe to delete, but the window forgets what you picked on the Settings page.
- Aimlock's window uses Microsoft Edge WebView2, which is part of Windows 11 and most copies of Windows 10. If it's missing, Aimlock tells you when it starts.
- The window comes in five colours. Pick one in Settings. "Collapse menu" shrinks the menu on the left to its icons. The back and forward buttons on the side of a mouse work like in a browser.
- Performance switches off things that cost FPS, one by one or with Balanced and Most FPS. The gain depends on your PC. The settings go in Deadlock's gameinfo.gi, and ones CompLock or another tool set there are left alone. "Game default" takes Aimlock's out again. Close Deadlock first. A Deadlock update can remove them, and the page then offers to put them back.
- The same page edits autoexec.cfg, the commands Deadlock runs when it starts. It points out lines Deadlock doesn't know. The file you had before is kept as autoexec.cfg.aimlock-backup.
- The Mods library page looks after your other mods. Drop .vpk, .zip, .7z or .rar files on the window to add mods, then switch them on and off. Drag a mod to change the order, or use its arrows. "Select" changes several mods at once, and "Update all" gets every update that "Check for mod updates" found. A download with several packs is one mod. Its Options button lists them all, so you can switch each one on or off. Ones that replace each other can't be on together. If they're only called pak81 and so on, "Get names" in that menu asks GameBanana for their real names. Where two mods change the same thing, the one that comes first wins, and the Conflicts tab shows which mods those are. "Get missing pictures" and "Check for mod updates" get the pictures and details of your GameBanana mods. Close Deadlock first. Older versions of Windows can't open .7z and .rar files. If yours can't, unpack the file with a program like 7-Zip and add the .vpk file inside.
- Home shows featured and popular mods from GameBanana. Pick a kind under the banner, or a hero to see mods for them. To keep Aimlock offline when it starts, switch off "Show popular mods on Home" in Settings > About.
- Store finds mods and sounds on GameBanana and installs them. Scroll down for more. Filters can leave out the hero or category you picked, hide NSFW mods or show only those, and hide outdated ones: mods not updated since Deadlock's update of 16 October 2026, which broke many skins, and ones their author marked as outdated. Hero skins picks a skin for each hero, or shuffles them all. The hero portraits there and in the hero menus come from deadlock-api.com. Files that GameBanana's virus scan hasn't cleared are refused. "Check for mod updates" is at the bottom of the window. Click a mod to open its page, with its description, pictures, changelog, comments and files. All but the comments are saved when you download it, so they also open without internet. You can also rename, reinstall or delete the mod there. Reinstall downloads the same file again and puts it back as it came.
- Downloads lists the mods you're getting, one after the other, while you use the rest of Aimlock. You can pause, resume, cancel or retry each one. They're installed and switched on by themselves, or once you close Deadlock. Closing Aimlock stops what's left and empties the list. Mods that are already installed stay.
- A profile remembers which mods are on and their order. Save, switch and delete them with the menu in the top left corner.
- Pictures their authors marked as sensitive are hidden. "Show sensitive pictures" on the Settings page, or in the Store's filters, shows them everywhere in Aimlock.
- Skin editor starts from a hero's normal look or a skin you have. Change its colours, portraits and sounds, and save it as a new mod. The skin you start from is never changed. Pictures must be PNG. Parts a hero shares with another keep their colours.
- Stats shows a player's matches, heroes and team-mates, how every hero is doing, and the leaderboards. It comes from deadlock-api.com, a community site, and is only fetched when you open the page or click something on it. Some players and matches may be missing.
- Mods that are off are kept in the "aimlock" folder next to Deadlock's addons folder. Aimlock moves and renames mods but never changes what's inside them. Delete puts a mod in the Recycle Bin. After you restore it there, it's back in the library, switched off.
- Mods from Deadlock Mod Manager and CompLock show up locked. "Bring them over" lets Aimlock look after the ones from Deadlock Mod Manager, and gets their pictures from GameBanana.
- "Start without mods" switches every mod off for that game, Aimlock's look included. "Start Deadlock" switches them on again.
- To update Aimlock, click "Check for a new Aimlock" in Settings > About, which asks GitHub. It never checks by itself. Then close Aimlock and run the newer Aimlock-Setup.exe. Your settings stay. To uninstall it, use Installed apps (Apps & features on Windows 10) in Windows' settings.
- Uninstalling leaves Deadlock as it is, with your mods, Aimlock's look and any FPS settings. To take those out too, first use "Remove pack", "Game default" on the Performance page and the Mods library.
- Windows may warn about an unknown publisher, because the app isn't signed. Click More info, then Run anyway.

Not affiliated with Valve. Valve doesn't officially support Deadlock mods, so use them at your own risk.
Aimlock's licence is in LICENSE. The licences of the work it's built with are in THIRD-PARTY.txt and Rust.html.
The window's layout follows Deadlock Mod Manager. None of its code or artwork is used here.

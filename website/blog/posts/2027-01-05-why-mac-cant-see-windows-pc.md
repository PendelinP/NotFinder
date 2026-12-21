---
title: Why your Mac can't see your Windows PC, and how to connect
description: Windows PCs rarely show up under Network in Finder, and some NAS drives don't either. Why that happens, how to connect anyway, and what to switch on.
date: 2027-01-05
related: android-phone-to-mac, cut-and-paste-on-a-mac
---

<!-- ASK: How did you reach your Synology from the Mac before NotFinder (Finder sidebar, ⌘K, from a Windows PC)? What annoyed you about it? One or two sentences, they open the post. -->

On Windows, Network in Explorer lists the other computers in the house, and you double-click one to see its shared folders. Finder has a Network location too. Open it in a home or office with both Macs and PCs, and you'll often find the other Macs and the NAS, but not the Windows PC that sits right next to them.

The PC is there. Your Mac just isn't listening on the channel the PC uses to say so.

## Why Finder doesn't list Windows PCs

Computers on a local network announce themselves, and Macs and Windows PCs do it in different ways.

- **Macs** announce themselves and look for others with **Bonjour**. Finder also understands NetBIOS, the old Windows way of browsing.
- **Windows 10 and 11** announce themselves with **WS-Discovery**, through a service called Function Discovery Resource Publication. macOS doesn't speak WS-Discovery.
- The old way was the Computer Browser service, and it needs SMB1. Since Windows 10 version 1709, Windows no longer installs SMB1 by default, and the Computer Browser goes with it ([Microsoft](https://learn.microsoft.com/en-us/windows-server/storage/file-server/troubleshoot/smbv1-not-installed-by-default-in-windows)).

So a current Windows PC tells the network it's there, in a language your Mac doesn't understand. File sharing itself works fine between the two. Only finding each other doesn't. Many NAS drives announce themselves in both ways, which is why they usually do show up in Finder.

## Connect anyway with Connect to Server

You don't need the PC in the sidebar to open its shared folders. You need its name.

1. On the PC, find the name under Settings › System › About, next to "Device name".
2. On the Mac, choose Go › Connect to Server in Finder, or press [[⌘K]].
3. Type `smb://`, the name and, if you know it, the shared folder: `smb://DESKTOP-4K2/Photos`. If the name doesn't work, use the PC's IP address instead.
4. Choose Registered User and sign in with the Windows account's user name and password.

The **+** button in that window keeps the address under Favorite Servers for next time.

If you want to know which folders a PC shares before you connect, Terminal can tell you. `smbutil view //anna@DESKTOP-4K2` asks for the password and lists the shares without mounting any of them.

## What to check on the Windows PC

When Connect to Server fails, the reason is almost always on the Windows side.

- **The network is set to Private.** On a public network, Windows hides itself and blocks file sharing. You'll find it under Settings › Network & internet › your connection › Network profile type.
- **Network discovery and File and printer sharing are on**, under Settings › Network & internet › Advanced network settings › Advanced sharing settings.
- **The folder is actually shared.** Right-click it, then Properties › Sharing.
- **You sign in with the password, not the PIN.** A Windows Hello PIN only works on that PC. With a Microsoft account, the user name is its email address. If that account has no password anymore, a local account just for sharing is the simplest way out.
- **Guest access is out.** Windows 11 version 24H2 Pro, Enterprise and Education require SMB signing for every connection ([Microsoft](https://learn.microsoft.com/en-us/windows-server/storage/file-server/smb-signing)), and a guest connection can't be signed. Your Mac signs by itself, so sign in with an account and it works.

## What to check on a NAS

Most NAS drives announce themselves to Macs out of the box. If yours doesn't show up in Finder, look for Bonjour in its file-sharing settings. On a Synology, the Bonjour options are under Control Panel › File Services › Advanced. The WS-Discovery switch for Windows PCs is on the SMB tab next to it.

## What NotFinder does about it

That gap is why NotFinder 0.1.16 has a **Network** section in the sidebar. It listens for Bonjour like Finder does, and it also asks the WS-Discovery question that Windows PCs answer. A NAS that answers both shows up once.

- At first the section holds one row, **Find Computers…**. NotFinder only looks at the network after you click it, because on macOS 15 and later, looking makes macOS ask whether the app may access the local network. If you said no, you can change it under System Settings › Privacy & Security › Local Network.
- Computers appear with their name and macOS's icon for their model. A Synology reports itself as an Xserve, so it gets the server icon.
- Click one, and macOS's own sign-in dialog appears, with the password from your keychain if you saved it there. Then you pick a shared folder, and it opens in a tab. Connected shares appear under **Servers**.
- The right-click menu has **Connect As…** to sign in as someone else, **Copy Address** and, for Macs with Remote Login, **Open over SFTP**.
- **Connect to Server…** in NotFinder now handles `smb://` addresses the same way and opens the share in NotFinder instead of Finder.

<!-- ASK: What do you use your NAS for? One sentence for this section. -->

<!-- ASK: Screenshot of the Network section with demo data (the existing ones show your Applications folder). And may your NAS names appear in it? -->

What it doesn't do yet, as of January 2027:

<!-- ASK: Test results: (1) sign in with a password and pick a share, (2) a real Windows PC, (3) the macOS 15 Local Network prompt in the release build. Whatever worked becomes a sentence; whatever wasn't tried stays in the list below. -->

- **Windows PCs are barely tested.** Finding them is covered by tests, but so far the section has only met NAS drives on a real network.
- It can't list a computer's shared folders without connecting to one first.
- It doesn't find WebDAV or NFS servers, and network shares aren't part of the search index.

The idea isn't mine, by the way. Someone asked for exactly this in Shuffle's [discussion #5](https://github.com/WizenPainter/shuffle/discussions/5) in July 2026. If it doesn't find something on your network that it should, [tell me on GitHub](https://github.com/PendelinP/NotFinder/issues/new?template=bug_report.yml).

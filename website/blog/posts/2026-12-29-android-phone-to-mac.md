---
title: How to copy photos from an Android phone to a Mac in 2026
description: Android File Transfer is gone from Google’s site and won’t run on Apple silicon after macOS 27. The ways that still work, with a cable or without.
date: 2026-12-29
related: why-im-building-a-finder-replacement, finder-alternatives-mac
---

On Windows you plug in your phone, it shows up in Explorer next to your drives, and you drag the photos off it. On a Mac you plug it in and nothing happens. Finder doesn't show Android phones at all.

For years the answer was Google's Android File Transfer app. That answer has expired, so here's what still works in December 2026: built in, wireless, with an extra app, and the way I do it.

## What happened to Android File Transfer

Google quietly removed the download link from android.com in February 2024, and since July 2024 the old address, android.com/filetransfer, redirects to Quick Share for Windows. Google's own help page for moving files to a computer now covers Windows and Chromebooks only.

The old installer still sits on Google's servers, but it's version 1.0.12 from 2018, and it's built for Intel Macs only. On Apple silicon it runs through Rosetta, and Apple has announced that [macOS 27 is the last version to support Rosetta](https://developer.apple.com/news/?id=w5ngl9k2). After that, Android File Transfer won't open on any Mac with Apple silicon. I wouldn't start relying on it now.

## The built-in way: Image Capture

macOS ships with Image Capture (in Applications), and it can import photos from an Android phone if the phone pretends to be a camera:

1. Plug in the phone with a cable that carries data, and unlock it.
2. Tap the "Charging this device via USB" notification.
3. Under "Use USB for", choose **PTP**. Samsung and other makers call it something slightly different; look for the option that mentions photos or images.
4. Open Image Capture, pick the phone, choose where the photos should go, and import.

It's free and needs nothing extra. But in this mode the phone only shares its photo folders (DCIM and Pictures, on the phone's own storage, not the SD card), and it only goes one way: you can't copy anything onto the phone.

## Without a cable

**AirDrop, from some Android phones.** Google's Quick Share can now send to AirDrop. According to [Google's help page](https://support.google.com/android/answer/9286773), that works from a Pixel 8a or later and from certain Samsung, OnePlus, Xiaomi, Motorola and other phones; Samsung lists the Galaxy S26 series. On the Mac, set AirDrop to "Everyone for 10 minutes" before you send.

**NearDrop.** [NearDrop](https://github.com/grishka/NearDrop) is a free, unofficial app that lets a Mac receive Quick Share transfers over your Wi-Fi network. Neither Google nor Samsung offers a Quick Share app for the Mac.

**Cloud.** Google Photos, or any cloud drive, gets your photos across eventually. Fine for a few pictures, slow for a few gigabytes of video.

## With an extra app

Most people who copy whole folders want the phone's full storage, not just the photo folders. That needs the phone's "File transfer" mode (MTP) and an app on the Mac that speaks it:

- **[OpenMTP](https://github.com/ganeshrvel/openmtp)** is free and open source. It's maintained, with releases now and then; 3.3.0 from August 2026 fixed a crash on macOS 27.
- **[MacDroid](https://www.macdroid.app/subscription)** is free for copying from the phone to the Mac; copying the other way needs PRO, $19.99 a year.

## With NotFinder

NotFinder has this built in, because "plug in your phone and copy your photos" was one of the first things on my list of Windows habits to bring along. Set the phone to **File transfer**, unlock it, and it appears under Devices in the sidebar, like a USB stick. From there it works like any folder:

- browse every folder on the phone, not just the photos,
- copy both ways, by dragging or with [[⌘C]] and [[⌘V]], whole folders included,
- rename, delete, create folders,
- and nothing to install: no Android File Transfer, no driver.

The phone support is [marcelkb](https://github.com/marcelkb)'s work. He built it for Shuffle first, in [pull request #65](https://github.com/WizenPainter/shuffle/pull/65): MTP in pure Rust, with no Android File Transfer and no libmtp underneath. NotFinder's version was rebuilt from the same design. When he opened that pull request, he had browsed a real Android phone and seen a Lenovo tablet show up, while copying in both directions had only run against a simulated phone in the tests.

So it has met few real phones so far. If yours misbehaves, [tell me which one](https://github.com/PendelinP/NotFinder/issues/new/choose).

## If the phone doesn't show up

- **Unlock it.** A locked phone doesn't share its files.
- **Check the USB mode.** Many phones start in charging-only mode. On Samsung phones with One UI 8, switch from "Charging phone only" to "Transferring files / Android Auto".
- **Try another cable.** Some cables carry power but no data.
- **Quit the other apps.** Only one app can hold the phone's connection at a time, so close Android File Transfer, OpenMTP or MacDroid first.

# Testing DDayOS on real PCs

So far DDayOS has only started in virtual machines. This page is for the person with the stick. You start one thing, wait, and bring back one folder. No programming needed.

**The test only looks at the PC.** It does not open, change or write to the disks inside it. The report has no serial numbers, network addresses, Wi-Fi names or user names.

## Which PCs

At least three. One PC can cover two rows.

| PC | Which test | Why |
|---|---|---|
| 8 GB of memory | long | Does the chat fit for 30 minutes? |
| 16 GB of memory | long | The same, with the large model |
| NVIDIA graphics card | quick | How fast is the open NVIDIA driver? Nobody knows yet |
| Bought in 2024 or later | quick | Newest Wi-Fi, sound and Secure Boot |

Only use PCs that are yours, or whose owner says yes. Not a company PC.

## Before you start: once

1. Plug the stick into your own Windows PC. Copy `report.sh`, `report.ps1` and `keys.py` from `tests/real-pc` into the folder **my-files** on the drive **DDAYOS**.
2. Eject the stick, then pull it out.

## On each PC

**BitLocker first.** Many Windows PCs are encrypted. Starting from a stick changes nothing. But if you change anything in the **firmware settings** (BIOS), Windows may ask for a 48-digit recovery key at the next start. So before you change a setting there, check that you can see that key at [aka.ms/myrecoverykey](https://aka.ms/myrecoverykey). No key? Then do not change the setting; skip that PC and write down why.

1. Save your work. Plug the PC into the mains. Plug the stick into a USB 3 socket (often blue, or marked SS), straight into the PC.
2. Choose **Restart** in Windows, not Shut down. Press the boot-menu key again and again as soon as the screen goes dark:

   | Maker | Key | | Maker | Key |
   |---|---|---|---|---|
   | Dell, Lenovo, Toshiba | F12 | | MSI, ASRock | F11 |
   | HP | Esc, then F9 | | Gigabyte | F12 |
   | ASUS laptop | Esc | | Acer | F12, sometimes off in the settings |
   | ASUS desktop board | F8 | | Samsung | F10 |

   On some laptops hold **Fn** too. No luck? In Windows: Settings, System, Recovery, Advanced startup, **Restart now**, then **Use a device**, and pick the USB stick.
3. Pick the USB stick. If the list shows it twice, take the one that says **UEFI**.
4. The DDayOS menu appears. Press **Enter** for the first line. Wait for the desktop. A browser opens by itself.
5. Wait until the DDayOS page shows the name of a model and a number of **tokens/s**. This can take 5 minutes.
6. Open the terminal: the **fourth** small picture next to the menu button, at the bottom left. Type one of these and press Enter:

   ```sh
   sh /media/ddayos/my-files/report.sh
   ```
   For the 8 GB and 16 GB PCs, the long test instead. It includes the quick one and takes about 45 minutes:
   ```sh
   sh /media/ddayos/my-files/report.sh --long
   ```
7. Leave the PC alone until it says **Finished**. The quick test takes about 5 minutes, up to 10 on a slow PC. DDayOS itself is closed near the end; that is part of the test.
8. While you are there, look at what no program can know, and write it down: Is the picture sharp? Do keyboard and touchpad work? Do you hear sound from a film? Is your Wi-Fi in the list?
9. Switch off from the menu. When the PC is off, pull the stick out.

## When something goes wrong

Write down the PC's name (on a sticker or in Windows under Settings, System, About), what you saw last, and take a photo of the screen.

| What you see | What to do |
|---|---|
| "Security violation", "hash is not allowed", or straight back to Windows | This PC trusts only Windows. The setting is called **Allow Microsoft 3rd-party UEFI CA**. Read the BitLocker note above before you touch it. Do not switch Secure Boot off |
| The stick is not in the list | Other USB socket, no hub. Then try the way through Windows in step 2 |
| **Black screen after the menu** | Wait 2 minutes. Does the Caps Lock light still change when you press the key? Write yes or no. Press **Ctrl+Alt+F2**: if text appears, log in as `dday` (password `live`) and type the command from step 6 with ` --no-models` at the end. Otherwise hold the power button for 10 seconds, start again and pick **Safe graphics, processor only**. Run the report there |
| The PC freezes during the test | Wait 5 minutes, then hold the power button for 10 seconds. **That is a result too.** The report on the stick already holds everything up to that point, and says where it stopped |
| "The stick cannot be written to" | Take photos of the text on the screen |

## The same stick inside running Windows

On any Windows 10 or 11 PC, best on an account **without** administrator rights. Open PowerShell and type this, with your own drive letter:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File F:\my-files\report.ps1
```

It starts DDayOS, measures it, closes it and looks for anything left behind. If Windows blocks a program, it writes that down. It never changes a Windows setting, and neither should you.

## Once, on any one PC: are saved keys safe?

With DDayOS booted, in the terminal. It saves a made-up key, uses it and then searches the whole stick for it, about 5 minutes. If you already keep keys on this stick, they are left alone.

```sh
python3 /media/ddayos/my-files/keys.py --raw
```

## Bring back

Copy the folder **my-files\reports** from the stick to your PC. For the tables, with Python:

```powershell
python tests\real-pc\compare.py F:\my-files\reports
```

## Undo

There is nothing to undo. Take out the stick and start the PC as always. DDayOS installs nothing, and the boot menu choice counts only once. Only if **you** changed a firmware setting, change it back.

## Pulling the stick while it writes

**Only with a spare stick that holds nothing you need. Never with your DDayOS stick.** The question is whether the stick still starts afterwards.

1. Write DDayOS onto the spare stick, start a PC from it and open the terminal.
2. Type `cp /media/ddayos/models/Qwen*.gguf /media/ddayos/my-files/pull-test` and pull the stick out after about 5 seconds.
3. Hold the power button until the PC is off. Plug the stick in and start from it again. Does the desktop come? Does the library open? Write it down.
4. Delete `my-files/pull-test` and repeat. The plan asks for 20 times; 5 already say a lot.
5. At the end, check every file. It takes a few minutes: `/media/ddayos/apps/linux-x64/ddayos --check --root /media/ddayos`

*Nothing on this page has been tried on a real PC yet. If a step is wrong, that is worth writing down.*

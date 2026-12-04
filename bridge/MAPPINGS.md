# MAPPINGS

Luokat ja kentät, joita bridge käyttää. Bridge resolvoi kaiken **nimellä** il2cpp:n kautta, joten offsetit ovat tässä vain tiedoksi ja tarkistusta varten.

| | |
|---|---|
| Pelin exe | `tld.exe` (ei `TheLongDark.exe`) |
| Vaihe 0 testattu | 2026-12-04, loki: GameAssembly 151 ms, il2cpp-exportit 10/10 |
| Pelin versio | `GameManager.m_GameVersionString` = `2.60 189457 S   DLC01  WintermuteDLC  DLC02` |
| Unity | `6000.0.60f1` |
| il2cpp metadata | v31 |
| Pelin changelist | 189457 (sandbox10-tallennuksen `m_Changelist`) |
| `GameAssembly.dll` | 92 329 472 tavua, muokattu 2026-11-05 |
| Dumpattu | 2026-12-04, Cpp2IL (master 2026-11-28), `diffable-cs` |

## Lataus

`UnityPlayer.dll` tuo `WINHTTP.dll`:n staattisesti (`WinHttpOpen`, `WinHttpGetIEProxyConfigForCurrentUser`, `WinHttpGetProxyForUrl`, `WinHttpCloseHandle`). Koska `winhttp.dll` ei ole KnownDLL, Windows lataa sen ensin pelikansiosta. `version.dll` on varalla, sillä `UnityPlayer.dll` tuo myös sen.

## Pääsy komponentteihin

Kaikki pelaajan komponentit ovat `GameManager`in staattisissa kentissä. Bridge lukee ne näin: ensin `il2cpp_class_is_inited(GameManager)`, sitten `il2cpp_class_get_static_field_data(GameManager)` + `il2cpp_field_get_offset(kenttä)`. Näin se ei koskaan käynnistä pelin static constructoria omasta säikeestään, mikä voisi käydä `il2cpp_field_static_get_value`lla. Jokaisen kentän tyyppi ja static-lippu tarkistetaan ennen käyttöä (`il2cpp_field_get_type` + `il2cpp_type_get_type`, `il2cpp_field_get_flags`). Jos jokin ei täsmää, ominaisuus on `unsupported`.

| Komponentti | Staattinen kenttä | Getteri | Offset (static) |
|---|---|---|---|
| `Condition` | `m_Condition` | `GetConditionComponent()` | 0x208 |
| `Hunger` | `m_Hunger` | `GetHungerComponent()` | 0x2A0 |
| `Thirst` | `m_Thirst` | `GetThirstComponent()` | 0x480 |
| `Fatigue` | `m_Fatigue` | `GetFatigueComponent()` | 0x258 |
| `Freezing` | `m_Freezing` | `GetFreezingComponent()` | 0x278 |
| `Inventory` | `m_Inventory` | `GetInventoryComponent()` | 0x318 |
| `PlayerManager` | `m_PlayerManager` | `GetPlayerManagerComponent()` | 0x378 |
| `TimeOfDay` | `m_TimeOfDay` | `GetTimeOfDayComponent()` | 0x490 |
| `Weather` | `m_Weather` | `GetWeatherComponent()` | 0x4C8 |
| `Wind` | `m_Wind` | `GetWindComponent()` | 0x4E8 |

Oletus, joka varmistetaan vaiheessa 2: kenttä on `null` päävalikossa ja latauksen aikana. `GameManager.IsMainMenuActive()` ja `GameManager.m_ActiveScene` (static string) kertovat, ollaanko pelissä.

## Pelaajan tila (vaihe 0)

Kaikki ovat `float`-tyyppisiä instanssikenttiä luokissa, jotka periytyvät `MonoBehaviour`ista.

| Ominaisuus | Luokka.kenttä | Offset | Huom | Testattu pelissä |
|---|---|---|---|---|
| HP | `Condition.m_CurrentHP` | 0x20 | Voi olla yli maxin: Well Fed antaa +5 % (`WellFed.m_MaxConditionBonusPercent`) | ✅ 2026-12-04 |
| HP max | `Condition.m_MaxHP` | 0x24 | | ei vielä |
| Nälkä | `Hunger.m_CurrentReserveCalories` | 0x20 | Max 2500. Syöminen näkyy `m_CaloriesToAddOverTime`ssa | ✅ 2026-12-04 |
| Nälkä max | `Hunger.m_MaxReserveCalories` | 0x78 | | ei vielä |
| Jano | `Thirst.m_CurrentThirst` | 0x24 | 0 = ei janoa, 100 = kuivunut | ✅ 2026-12-04 |
| Jano max | `Thirst.m_MaxThirst` | 0x28 | | ei vielä |
| Väsymys | `Fatigue.m_CurrentFatigue` | 0x24 | 0 = levännyt | ✅ 2026-12-04 |
| Väsymys max | `Fatigue.m_MaxFatigue` | 0x28 | | ei vielä |
| Kylmyys | `Freezing.m_CurrentFreezing` | 0x28 | 0 = lämmin (tracessa 0 sisällä tulen ääressä) | trace |
| Kylmyys max | `Freezing.m_MaxFreezing` | 0x2C | | ei vielä |

Janon, väsymyksen ja kylmyyden asteikko kasvaa huonompaan päin, joten Whiteoutin palkki on `1 - current / max`, kuten pelin HUDissa.

Hyödyllisiä metodeja myöhemmille vaiheille: `Hunger.AddReserveCalories`, `Freezing.CalculateBodyTemperature()`. Ne tarkistetaan dumpista tarkemmin vaiheessa 5.

## Sijainti kartalle (0.1.1)

| Polku | Luokka.kenttä | Offset | Tyyppi | Testattu pelissä |
|---|---|---|---|---|
| `player.position` | `PlayerManager.m_LastPlayerPosition` | 0x2B0 | Vector3 | ✅ 2026-12-04, päivittyy liikkuessa ja kartta seuraa |
| `player.save_position` | `PlayerManager.m_SaveGamePosition` | 0x194 | Vector3 | ei vielä. Todennäköisesti vain tallennettaessa. |
| `game.scene` | `GameManager.m_ActiveScene` (static string) | 0x70 | string | ✅ `MainMenu`, `CampOffice`, `LakeRegion` |

`PlayerManager` haetaan `GameManager.m_PlayerManager`-staattisesta kentästä. Vector3:n tyypiksi tarkistetaan vain `VALUETYPE`, ja kolme floatia luetaan peräkkäin. Kartta käyttää `player.position`ia ja varalla `save_position`ia, jos ensimmäinen on nolla.

Jos `m_LastPlayerPosition` ei päivity jatkuvasti, vaihtoehto on lukea pelaajan `Transform.position` pääsäiehookissa (vaihe 3).

## Maailma ja uni (0.1.3, trace 2026-12-04)

| Polku | Luokka.kenttä | Tyyppi | Huom |
|---|---|---|---|
| `world.weather` | `Weather.m_CurrentWeatherStage` | enum `WeatherStage` | 0 DenseFog, 1 LightSnow, 2 HeavySnow, 3 PartlyCloudy, 4 Clear, 5 Cloudy, 6 LightFog, 7 Blizzard, 8 ClearAurora, 9 ToxicFog, 10 ElectrostaticFog, 11 Undefined |
| `world.indoors` | `Weather.m_IsIndoors` | enum `IndoorState` | -1 NotSet, 0 Outdoors, 1 Indoors |
| `world.temperature` | `Weather.m_CurrentTemperature` | float °C | −8,3 ulkona LakeRegionissa |
| `world.wind_strength` | `Wind.m_CurrentStrength` | enum `WindStrength` | 0 Calm … 4 Blizzard |
| `world.wind_mph` | `Wind.m_CurrentMPH` | float | Whiteout näyttää km/h |
| `world.wind_angle` | `Wind.m_CurrentAngleDeg` | float | suunta asteina |
| `world.windchill` | `Wind.m_WindChill` | float °C | |
| `player.sleeping` | `Rest.m_Sleeping` | bool | 1 h uni 19:03:13–19:03:21 |

## Tallennus (0.2.1)

| Mitä | Kenttä / kutsu | Testattu pelissä |
|---|---|---|
| Tallennus | `GameManager.TriggerSurvivalSaveAndDisplayHUDMessage()` pääsäikeessä, varalla `ForceSaveGame()` | ei vielä |
| ~~Tallennuspyyntölippu~~ | `GameManager.m_CheckPointSaveRequested` | ❌ 2026-12-04: lippu nousi, mutta survival ei tallentanut. Todennäköisesti vain tarinatilaa varten. |
| Taustalla ajo | `UnityEngine.Application.set_runInBackground(bool)` (UnityEngine.CoreModule) | ei vielä |

## Tavaran lisäys (0.2.0)

| Mitä | Kutsu | Huom |
|---|---|---|
| Lisää reppuun | `PlayerManager.AddItemCONSOLE(string name, int count, float normalizedCondition)` (RVA 0xD104B0) | Pelin `add`-konsolikomennon funktio. Palauttaa `GearItem`in tai `null`, jos nimeä ei tunneta. ✅ 2026-12-04 (Cougar Claw Knife). Vaatii, että `Update` pyörii. Tarkista testin jälkeen, nostaako se `PlayerManager.m_CheatsUsed`-lipun. |
| Pääsäie | `GameManager.Update()` (RVA 0xC65F30) | Hook, katso README |

Vaihtoehtoja, jos `AddItemCONSOLE` ei toimi: `PlayerManager.InstantiateItemInPlayerInventory(string, int, float, InventoryInstantiateFlags)`. Siitä on kolme ylikuormitusta, joissa kaikissa on 4 parametria, joten oikea pitää valita parametrityypin perusteella.

## Trace 2026-12-04 (noin 3 min, 2 431 kenttää, 125 komponenttia)

Havainnot myöhempiä vaiheita varten:

| Aihe | Kentät |
|---|---|
| Syöminen | `Hunger.m_CaloriesToAddOverTime`, `m_CaloriesLeftToAdd`, `m_CalroiesToAddOverTimeDuration` (kirjoitusvirhe on pelissä) |
| Juoksu | `Fatigue.m_HeavyBreathingState` 0/1/2, `Freezing.m_TemperatureBonusFromRunning` |
| Tuli | `Freezing.m_HoursInRangeOfFire`, `m_CurrentWarmingPerHour` |
| Uni | `Rest.m_Sleeping`, `m_SleepDurationHours`, `m_NumSecondsSleeping`, `m_TimeAccelerated` |
| Ajan kulutus | `PassTime.m_TimeAccelerated`, `m_PassTimeDurationMilliseconds` |
| Kellonaika | `Rest.m_HourLastFrame` (tunti), `TimeOfDay.m_HoursSurvivedLastFrame`, `m_DaysSurvivedLastFrame`, `m_WasNightLastFrame`. Minuuttitarkka aika on UniStormissa, joka ei näy GameManagerin komponenteissa. Haetaan vaiheessa 6 metodikutsulla. |
| Sisätilat | `SceneTransitionData.m_LastOutdoorScene`, `m_PosBeforeInteriorLoad` |
| Revontulet | `AuroraManager.m_NumAurorasForSave`, `m_LastAuroraDays` |
| Vaivat | Jokaisella oma komponentti: `Hypothermia.m_Active`, `FoodPoisoning.m_Active`, `CabinFever.m_Active`/`m_RiskActive`, `IntestinalParasites.m_HasParasites`, `WellFed.m_Active`, `Fear.m_HasAffliction` … Nyrjähdykset ja haavat ovat listoissa, eivät näy tracessa. |
| Inventaario | Ei primitiivikenttiä, kaikki on listoissa. Vaihe 7 vaatii metodikutsut pääsäikeessä. |

Tavaran pudotus ei näy tracessa, koska inventaario on listoissa.

## Pääsäiehook (vaihe 3)

| Ehdokas | Miksi |
|---|---|
| `GameManager.Update()` | Instanssimetodi, ajetaan joka frame. Ensisijainen. |
| `GameManager.LateUpdate()` | Varalla |

Haetaan `il2cpp_class_get_method_from_name(GameManager, "Update", 0)`, ja `MethodInfo`:n ensimmäinen kenttä on natiivi funktio-osoitin, joka hookataan.

## Ehdokkaat myöhemmille vaiheille (ei vielä tutkittu)

| Ominaisuus | Ehdokas |
|---|---|
| Kellonaika | `TimeOfDay` (`TimeOfDay.Instance`, metodit selvitetään) |
| Sää | `WeatherTransition` (`m_CurrentWeatherSet`, `WeatherStage`), `WeatherTransition.m_SuppressBlizzards` (static) |
| Lämpötila | `Weather.m_*TempMin/MaxCelsius`, `Weather.m_IndoorTemperatureCelsius` |
| Tuuli | `Wind.m_ActiveSettings` / `m_TargetSettings` (`ActiveWindSettings`), `Wind.m_MaxWindMPH` |
| Inventaario | `Inventory`, `GearItem`, `GearItemData` |

## Miten dumppi tehtiin

```
dotnet Cpp2IL.dll \
  --force-binary-path GameAssembly.dll \
  --force-metadata-path tld_Data/il2cpp_data/Metadata/global-metadata.dat \
  --force-unity-version 6000.0.60f1 \
  --output-as diffable-cs --output-to dump --use-processor attributeinjector
```

Cpp2IL:n NuGet-syöte `nuget.samboy.dev` ei ollut saatavilla, joten käännöksessä käytettiin nuget.orgin `Disarm 2022.1.0-master.99` -versiota ja poistettiin neljä ARM-casea. x64-dumppiin sillä ei ole vaikutusta. Dumpin Assembly-CSharp-, TLD.*- ja UnityEngine.CoreModule-osat ovat zipattuna pelikansiossa `Claude outputs/tld-dump-189457.zip`, eikä sitä viedä repoon.

# Speed

Nanoseconds for one URL, or for one whole text of 22,000 to 49,000 bytes in the percent rows. Less is better. An empty place
was not measured.

This library, and url:

| Workload | rattle_url, Rattle | rattle_url, rustc | url 2.5.9, rustc |
|---|---:|---:|---:|
| url_parse | 283 | 322 | 641 |
| url_parse_plain | 337 | 316 | 499 |
| url_parse_international | 770 | 807 | 852 |
| url_join | 123 | 147 | 338 |
| url_query | 759 | 1,010 | 1,315 |
| percent_encode | 56,752 | 56,422 | 66,689 |
| percent_decode | 46,303 | 48,102 | 76,230 |
| percent_encode_plain | 15,619 | 16,478 | 21,133 |
| percent_decode_plain | 15,283 | 12,678 | 49,110 |

Rivals, all in Rattle:

| Workload | rattle_url | slither | url-parts | rattlebell url | PraxisGrove | url-rattle | percent-encoding-rattle |
|---|---:|---:|---:|---:|---:|---:|---:|
| url_parse | 283 | 760 |  |  |  |  |  |
| url_parse_plain | 337 | 793 | 262 | 403 | 154 | 373 |  |
| url_parse_plain_and_format |  |  |  |  | 243 |  |  |
| url_parse_international | 770 | 1,263 |  |  |  |  |  |
| url_join | 123 | 436 |  |  |  |  |  |
| percent_encode | 56,752 | 158,504 |  |  | 51,616 |  | 50,440 |
| percent_decode | 46,303 | 39,018 |  |  | 40,938 |  | 33,098 |
| percent_encode_plain | 15,619 | 92,069 |  |  | 25,683 |  | 5,390 |
| percent_decode_plain | 15,283 | 21,360 |  |  | 14,846 |  | 18,692 |

Medians of 9 runs of each program in turn, on 2027-01-01, on an Intel Core i9-10910 (20 threads), x86-64 Linux in a
container. No other build or test ran in the container meanwhile. The host's other work wasn't stopped, so expect a few per
cent of noise. rustc 1.96.1 in release mode; everything in Rattle at `3237c149` with `o3`.

## Where this library loses

- url-parts and PraxisGrove/rattle-url parse plain URLs faster. They read a grammar like that of RFC 3986 and not the URL
  Standard, and give separate strings. `url_parse_plain_and_format` is PraxisGrove's time with writing the URL again. The time
  of url-parts has that in it, and so has that of slither and rattlebell url.
- percent-encoding-rattle has SIMD code. It encodes a text with nothing to change 2.9 times as fast, and is ahead on mixed
  text in both directions.
- slither and PraxisGrove/rattle-url decode mixed text faster. PraxisGrove also encodes mixed text and decodes plain text a
  little faster. It escapes another set of characters, so its checksums differ.

slither is the only rival that follows the URL Standard with international names. This library is faster in all its rows but
`percent_decode`. The checksum of a workload is the same for every program but PraxisGrove's.

## Commands

```sh
bazel build //bench:bench_url && bazel-bin/bench/bench_url            # rattle_url, Rattle
(cd bench && cargo run --release)                                    # rattle_url, rustc
(cd bench/original && cargo run --release)                           # url 2.5.9 under the name rattle_url, the same source
```

The rivals ran through small programs, not kept here, that run the same workloads:

- [jowharshamshiri/slither](https://github.com/jowharshamshiri/slither) at `9abc409134c2544dc57138b6cf89aae3907278eb` (Apache-2.0). It is written
  for a newer Rattle; its attribute for macOS was taken out of a copy, so that this one builds it.
- [rattlery/seeds](https://github.com/rattlery/seeds) `url-parts` at `f1888b22d69e3ee6422087bc377ffdbe6832afd1` (Apache-2.0).
- [rattlebell/fundamentals](https://github.com/rattlebell/fundamentals) `url` at `466245cfdc76da654825fe44633adc8950090be3` (Apache-2.0).
- PraxisGrove/rattle-url at `094e81ea601c66955cefab5534ecaa8ad1b7b6a4` (Apache-2.0).
- jiayaoqijia/url-rattle at `7078a77e501a18add2a8512df06ef226b4eea200` and jiayaoqijia/percent-encoding-rattle at
  `34b6df0f8349cf8b18faa7a63048a6ce5805ec79`, both GPL-3.0, as black boxes: their source was not read.

## Raw numbers

Workload, program, iterations, checksum, then the nanoseconds of each run for all iterations. `rust` is this library with
rustc, `rust-original` is url, `rattle` is this library with Rattle, and the rest are the rivals.

```
url_parse rust 200000 df727d7fb33f488a 69476134 73402356 66490207 59104512 59720372 63139632 64361490 75080348 57365589
url_parse rust-original 200000 df727d7fb33f488a 117818455 140072414 131382360 124282156 125252260 141880112 128226146 141455146 112074357
url_parse rattle 200000 df727d7fb33f488a 56580239 55784267 71788543 62647388 55912642 54690057 68406040 81504118 54933837
url_parse rattle-slither 200000 df727d7fb33f488a 152032961 152819910 145395938 162965145 166985793 169520314 141393897 149455170 143672876
url_parse_plain rust 200000 a8cb8d60db0cf400 82662346 68040680 63181987 61374578 57249128 60098087 75666021 67411790 56711546
url_parse_plain rust-original 200000 a8cb8d60db0cf400 94840080 104409882 105521394 99789810 99302744 95242154 101474940 125123646 89865189
url_parse_plain rattle 200000 a8cb8d60db0cf400 53572710 76837337 67392573 60715943 54309956 68473842 72993541 74785332 53284496
url_parse_plain rattle-praxis 200000 4e5508808149cce8 28971360 32239789 30497991 36544581 29726026 34261511 30708517 33188716 28293435
url_parse_plain rattle-url-rattle 200000 a8cb8d60db0cf400 72502570 75720844 74617328 80706532 77761161 77156207 71243717 73952948 67709925
url_parse_plain rattle-slither 200000 a8cb8d60db0cf400 182597967 162910145 193184062 158626936 152298251 200700054 143555651 158457870 157753093
url_parse_plain rattle-url_parts 200000 a8cb8d60db0cf400 54863934 70807071 47833000 46147334 48899655 55129561 52455476 53832565 47407937
url_parse_plain rattle-rattlebell__url 200000 a8cb8d60db0cf400 86626462 97758373 74273291 71688402 77209211 82725137 80528350 81034129 72605183
url_parse_plain_and_format rattle-praxis 200000 44d0225257da2863 45711618 49661731 48665121 55200936 47716312 56562436 47099411 51817588 44134585
url_parse_international rust 200000 3e32ce0ae0daea14 159381872 162440809 201606530 161453147 148610152 147967518 209311759 162169206 141446715
url_parse_international rust-original 200000 3e32ce0ae0daea14 173275390 170318426 175940253 168037582 169549282 158462169 173430628 194039791 154048606
url_parse_international rattle 200000 3e32ce0ae0daea14 135450946 150453402 159815504 154043670 134568348 159982890 163951232 214722160 132644674
url_parse_international rattle-slither 200000 3e32ce0ae0daea14 266032861 299943937 243492279 237060464 232092181 292117527 246731112 255011313 252664383
url_join rust 200000 983f44273f0b4ce4 31664535 29819124 29406417 29398743 26981967 27469844 35292817 30562156 25604715
url_join rust-original 200000 983f44273f0b4ce4 58764366 69325170 67661488 67610687 59423009 58680866 79249526 70940337 56600817
url_join rattle 200000 983f44273f0b4ce4 23091788 23187734 25965217 26873971 22643005 25061005 24676028 28997203 21957284
url_join rattle-slither 200000 983f44273f0b4ce4 119404957 115098490 86790439 85792497 83359722 108173600 87237693 86602991 87299651
url_query rust 200000 4b810bf751905e41 192445118 216226064 202033434 202271679 191118175 185502810 213569073 219216228 178218492
url_query rust-original 200000 4b810bf751905e41 249186238 253292915 298793207 267152680 245083402 263006658 272878404 307275736 252893911
url_query rattle 200000 4b810bf751905e41 140988369 144309500 156631525 165135363 145533478 151767196 152702986 170494692 138954405
percent_encode rust 200 25b16a3644948b7b 11124299 11503045 11567245 11284345 11116100 10526432 13556359 11854703 10081622
percent_encode rust-original 200 25b16a3644948b7b 12703489 13337862 14958014 14593295 12506528 12461821 15390742 14547351 12719628
percent_encode rattle 200 25b16a3644948b7b 10778211 10787740 11851659 12423848 11310301 12023448 11350354 12232799 10755261
percent_encode rattle-praxis 200 8e1cc86c4da2ce26 9193284 10829019 10323285 11013558 10859512 12565183 9605303 10213932 9202762
percent_encode rattle-percent-rattle 200 25b16a3644948b7b 10790374 10284296 10062641 10767580 11295069 10088082 9311583 9781024 8872155
percent_encode rattle-slither 200 25b16a3644948b7b 34024501 34739060 34243531 29511097 29613419 34333696 30028008 31700712 30869579
percent_decode rust 200 5b3015cbe43723db 9250159 14332775 9618442 10692665 9425842 8952772 12790945 9805552 9620326
percent_decode rust-original 200 5b3015cbe43723db 15246071 15228936 17133326 29189281 14894903 14995846 17881556 17131454 15057542
percent_decode rattle 200 5b3015cbe43723db 8992224 9309462 9014661 10006906 10025446 9260697 9113405 9525885 8715987
percent_decode rattle-praxis 200 03309a9706edd7e6 8187580 7731479 8122016 9148572 10838199 8422968 7804090 8269250 7524787
percent_decode rattle-percent-rattle 200 5b3015cbe43723db 6609605 9214414 6500574 7454892 6619544 25201011 6380461 6688306 6370867
percent_decode rattle-slither 200 5b3015cbe43723db 7803617 12221250 8186685 7073729 7004701 8331864 8885515 7299482 6859360
percent_encode_plain rust 200 b2c89570949135d6 3245193 5228442 3295602 3731280 3224351 3216043 4108879 3389397 2995384
percent_encode_plain rust-original 200 b2c89570949135d6 4276038 5004555 4226638 4311095 3707942 3654301 3966142 4260867 3667345
percent_encode_plain rattle 200 b2c89570949135d6 2811170 2992807 3100631 3439613 3183151 3181628 3123842 3276726 2764407
percent_encode_plain rattle-praxis 200 9f918416d35b38d4 5304570 5926338 5031479 5621821 5004914 6188187 4859886 5136550 4489867
percent_encode_plain rattle-percent-rattle 200 b2c89570949135d6 1024592 1449668 1078021 1215325 1068249 1144001 1044211 1107431 977094
percent_encode_plain rattle-slither 200 b2c89570949135d6 20406169 21302954 18887656 16969249 16982609 18977257 18413711 18112259 16830418
percent_decode_plain rust 200 b2c89570949135d6 2500403 2742011 2535685 2511770 2572133 2430846 3775998 2605975 2313729
percent_decode_plain rust-original 200 b2c89570949135d6 9441524 9822052 14045896 10583443 9330764 9250731 10046350 10600860 9230283
percent_decode_plain rattle 200 b2c89570949135d6 2758608 2904096 3065612 3287332 3056585 3240644 3043189 3457192 2751268
percent_decode_plain rattle-praxis 200 b2c89570949135d6 2948228 2878837 3024521 3395450 2824011 3650685 2969201 3106801 2817926
percent_decode_plain rattle-percent-rattle 200 b2c89570949135d6 3738315 5671067 3690980 4104449 3526755 5790900 3674115 3762634 3377812
percent_decode_plain rattle-slither 200 b2c89570949135d6 4595899 4485420 4701404 4160916 4108636 4633174 4184266 4272074 4051833
```

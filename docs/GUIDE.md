# Prova without code

**What is it?** A program on a blockchain can be replaced by a newer version. The records it keeps stay as they are, and other programs go on calling it. If the new version cannot read the old records, people cannot use what they have stored there. Prova tries the new version on a copy of the real records first, and shows what would stop working.

*Prova* is the Turkish word for trying on a piece of clothing before it is finished. It is also the word for a rehearsal.

**What do I see?** Each thread on the site is one question put to both versions. A whole thread means both gave the same answer. A cut thread means the new version failed.

**Has this ever happened?** Yes. In 2022 Compound, a lending service on Ethereum, replaced one program, and [people could not withdraw their ETH for a week](https://www.comp.xyz/t/ceth-price-feed-incident-post-mortem/3578). In 2023 [about $110 million got stuck](https://cointelegraph.com/news/bug-in-aave-v2-polygon-causes-some-assets-to-become-stuck-in-contracts) on Aave in a similar way. Nobody attacked them and no money was lost. The new program did not fit an older one. Prova looks for that on Stellar.

**What happened on Stellar on 19 December?** A lending pool was replaced by a version that no longer had a function ten other programs used. Two of them were replaced at the same moment. Eight followed 25 seconds later. After that it worked again, and nobody ran into the gap. If one of those programs had belonged to somebody else, it would have stayed broken until its owner noticed.

**What if somebody else replaces a program mine uses?** Give Prova the address of yours on [the Watch page](https://prova-two-rho.vercel.app/watch.html). It finds the programs yours depends on and tries each new version with yours. It can look again every six hours.

**What is the Gate?** When several programs have to change together, the Gate changes them in one step, or not at all. The people who approve can repeat the test themselves first. If something changed after they looked, it refuses. It runs on a test network and nobody outside has audited it.

**Does Prova tell me an upgrade is safe?** No. It shows what it tried, what broke and what it did not try.

**Where do I start?** [Watch the demo](https://prova-two-rho.vercel.app/demo.html). It plays by itself and takes about two and a half minutes.

[Türkçe](GUIDE.tr.md) | [Español](GUIDE.es.md)

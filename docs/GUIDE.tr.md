# Kod bilmeden Prova

**Nedir?** Blokzincirdeki bir program yeni sürümüyle değiştirilebilir. Tuttuğu kayıtlar olduğu gibi kalır, başka programlar da onu çağırmaya devam eder. Yeni sürüm eski kayıtları okuyamazsa insanlar orada sakladıklarını kullanamaz. Prova yeni sürümü önce gerçek kayıtların bir kopyasında dener ve neyin çalışmaz hale geleceğini gösterir.

Adı, dikilen kıyafetin bitmeden giyilip denenmesinden ve sahne provasından geliyor.

**Sitede ne görüyorum?** Her iplik, iki sürüme de sorulan bir soru. Sağlam iplik, ikisinin aynı cevabı verdiğini gösterir. Kopuk iplik, yeni sürümün hata verdiğini.

**Bu hiç yaşandı mı?** Evet. 2022'de Ethereum'daki borç verme servisi Compound bir programını değiştirdi ve [insanlar bir hafta ETH'lerini çekemedi](https://www.comp.xyz/t/ceth-price-feed-incident-post-mortem/3578). 2023'te Aave'de benzer bir hata [yaklaşık 110 milyon doları kilitledi](https://cointelegraph.com/news/bug-in-aave-v2-polygon-causes-some-assets-to-become-stuck-in-contracts). İkisi de saldırı değildi, para kaybı olmadı. Yeni program eskisine uymuyordu. Prova bunu Stellar'da arar.

**Stellar'da 19 Aralık'ta ne oldu?** Bir kredi havuzu, on başka programın kullandığı bir fonksiyonu artık içermeyen bir sürümle değiştirildi. Bu programların ikisi aynı anda değişti, sekizi 25 saniye sonra. Ondan sonra yeniden çalıştı ve bu boşluğa kimse denk gelmedi. Programlardan biri başkasına ait olsaydı, sahibi fark edene kadar bozuk kalırdı.

**Benim programımın kullandığı bir programı başkası değiştirirse?** [Nöbet sayfasında](https://prova-two-rho.vercel.app/watch.html?lang=tr) Prova'ya kendi programının adresini ver. Neye bağlı olduğunu bulur ve her yeni sürümü seninkiyle birlikte dener. İstersen altı saatte bir yeniden bakar.

**Gate nedir?** Birkaç programın birlikte değişmesi gerektiğinde Gate hepsini tek adımda değiştirir ya da hiçbirini değiştirmez. Onaylayacak kişiler denemeyi önce kendileri tekrarlayabilir. Onlar baktıktan sonra bir şey değiştiyse reddeder. Test ağında çalışır, dışarıdan kimse denetlemedi.

**Prova bir güncellemenin güvenli olduğunu söyler mi?** Hayır. Neyi denediğini, neyin bozulduğunu ve neyi denemediğini gösterir.

**Nereden başlayayım?** [Demoyu izle](https://prova-two-rho.vercel.app/demo.html?lang=tr). Kendi kendine oynar, yaklaşık iki buçuk dakika sürer.

[English](GUIDE.md) | [Español](GUIDE.es.md)

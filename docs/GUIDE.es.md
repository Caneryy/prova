# Prova sin código

**¿Qué es?** Un programa en una blockchain se puede sustituir por una versión nueva. Los datos que guarda se quedan como están, y otros programas lo siguen llamando. Si la versión nueva no puede leer los datos viejos, la gente no puede usar lo que tiene guardado ahí. Prova ensaya antes la versión nueva con una copia de los datos reales y muestra qué dejaría de funcionar.

*Prova* significa en turco la prueba de una prenda antes de terminarla, y también un ensayo.

**¿Qué veo en la página?** Cada hilo es una pregunta hecha a las dos versiones. Un hilo entero significa que ambas respondieron lo mismo. Un hilo cortado, que la nueva falló.

**¿Ha pasado alguna vez?** Sí. En 2022 Compound, un servicio de préstamos en Ethereum, sustituyó un programa y [la gente no pudo retirar su ETH durante una semana](https://www.comp.xyz/t/ceth-price-feed-incident-post-mortem/3578). En 2023 [unos 110 millones de dólares quedaron bloqueados](https://cointelegraph.com/news/bug-in-aave-v2-polygon-causes-some-assets-to-become-stuck-in-contracts) en Aave de forma parecida. No fueron ataques y no se perdió dinero. El programa nuevo no encajaba con uno anterior. Prova busca eso en Stellar.

**¿Qué pasó en Stellar el 19 de diciembre?** Un pool de préstamos se sustituyó por una versión que ya no tenía una función que usaban otros diez programas. Dos de ellos cambiaron en el mismo momento. Los otros ocho, 25 segundos después. Después volvió a funcionar, y nadie se topó con el hueco. Si uno de esos programas hubiera sido de otra persona, habría seguido roto hasta que su dueño lo notara.

**¿Y si otro sustituye un programa que usa el mío?** Dale a Prova la dirección del tuyo en [la página Vigía](https://prova-two-rho.vercel.app/watch.html?lang=es). Encuentra de qué programas depende y prueba cada versión nueva con el tuyo. Puede volver a mirar cada seis horas.

**¿Qué es el Gate?** Cuando varios programas tienen que cambiar a la vez, el Gate los cambia en un solo paso, o no cambia ninguno. Quienes aprueban pueden repetir antes el ensayo. Si algo cambió después de que miraran, se niega. Funciona en una red de pruebas y nadie de fuera lo ha auditado.

**¿Prova me dice que una actualización es segura?** No. Muestra qué probó, qué se rompió y qué no probó.

**¿Por dónde empiezo?** [Mira la demo](https://prova-two-rho.vercel.app/demo.html?lang=es). Se reproduce sola y dura unos dos minutos y medio.

[English](GUIDE.md) | [Türkçe](GUIDE.tr.md)

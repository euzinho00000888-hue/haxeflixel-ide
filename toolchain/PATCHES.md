# Patches aplicados ao Lime/OpenFL (para build HTML5 sem binários nativos)

O Lime vem do repositório `openfl/lime` (MIT), OpenFL de `openfl/openfl`, Flixel do zip enviado.
O Android/ARM64 não tem `lime.ndll`, `webify`, Java/Batik nem `crossbyte`. Como o alvo é só HTML5,
foram aplicados estes patches:

1. `lime/haxelib.json`, `openfl/haxelib.json`: `dependencies` removidas (libs nativas desktop não são usadas).
2. `lime/include.xml`: linhas `${haxelib:StageWebView}` removidas.
3. `lime/tools/tools.hxml`: removido `-lib crossbyte` (servidor embutido; o IDE serve o preview em Rust).
4. `lime/tools/TtfMetrics.hx` (novo): leitor TrueType em Haxe puro (nome da fonte e métricas).
5. `lime/src/lime/tools/HXProject.hx` e `lime/tools/platforms/HTML5Platform.hx`: usam `TtfMetrics`
   no lugar de `Font.fromFile` (que exige `lime.ndll`).
6. `lime/src/lime/tools/HTML5Helper.hx`: pula `webify` (conversão .woff) quando indisponível.

Avisos de "icon"/"lime.ndll"/"batik" no log do build são da geração do ícone e são não fatais.
7. `lime/dependencies/` (howler.min.js etc.) incluída: o runtime de áudio do HTML5 depende dela.

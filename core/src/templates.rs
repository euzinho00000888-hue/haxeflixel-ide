//! Modelos de projeto HaxeFlixel (somente código; nenhum asset binário).

pub struct Template {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
}

pub const TEMPLATES: &[Template] = &[
    Template { id: "starter", title: "Coletor de moedas", description: "Jogador com teclado/toque, moedas e placar. Bom ponto de partida." },
    Template { id: "blank", title: "Em branco", description: "Apenas um estado com um texto na tela." },
];

pub fn is_template(id: &str) -> bool {
    TEMPLATES.iter().any(|t| t.id == id)
}

/// Pacote Haxe válido (minúsculas/dígitos/_) derivado do nome do projeto.
pub fn package_for(name: &str) -> String {
    let mut s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    if s.chars().next().map_or(true, |c| c.is_ascii_digit()) {
        s.insert(0, 'g');
    }
    format!("com.hxide.{s}")
}

const PROJECT_XML: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<project>
	<meta title="{{NAME}}" package="{{PKG}}" version="1.0.0" company="HaxeFlixel IDE" />
	<app main="Main" path="export" file="{{NAME}}" />

	<window width="640" height="360" fps="60" background="#000000" hardware="true" vsync="false" />
	<window if="html5" resizable="true" />
	<window if="mobile" orientation="landscape" fullscreen="true" resizable="false" />
	<window if="desktop" orientation="landscape" fullscreen="false" resizable="true" />

	<source path="source" />
	<assets path="assets" />

	<haxelib name="flixel" />

	<haxedef name="FLX_NO_DEBUG" unless="debug" />
	<haxedef name="FLX_NO_FOCUS_LOST_SCREEN" />
</project>
"##;

const MAIN_HX: &str = r#"package;

import flixel.FlxGame;
import openfl.display.Sprite;

class Main extends Sprite
{
	public function new()
	{
		super();
		addChild(new FlxGame(0, 0, PlayState));
	}
}
"#;

const BLANK_PLAYSTATE: &str = r#"package;

import flixel.FlxState;
import flixel.text.FlxText;

class PlayState extends FlxState
{
	override public function create()
	{
		super.create();
		var t = new FlxText(0, 150, 640, "{{NAME}}", 32);
		t.alignment = CENTER;
		add(t);
	}

	override public function update(elapsed:Float)
	{
		super.update(elapsed);
	}
}
"#;

const STARTER_PLAYSTATE: &str = r#"package;

import flixel.FlxG;
import flixel.FlxSprite;
import flixel.FlxState;
import flixel.group.FlxGroup.FlxTypedGroup;
import flixel.text.FlxText;
import flixel.math.FlxMath;
import flixel.util.FlxColor;

class PlayState extends FlxState
{
	var player:FlxSprite;
	var coins:FlxTypedGroup<FlxSprite>;
	var scoreText:FlxText;
	var score:Int = 0;

	override public function create()
	{
		super.create();
		bgColor = 0xFF1B1F3B;

		coins = new FlxTypedGroup<FlxSprite>();
		for (i in 0...8)
			spawnCoin();
		add(coins);

		player = new FlxSprite(FlxG.width / 2 - 16, FlxG.height / 2 - 16);
		player.makeGraphic(32, 32, FlxColor.CYAN);
		player.drag.set(900, 900);
		player.maxVelocity.set(240, 240);
		add(player);

		scoreText = new FlxText(8, 8, 0, "Moedas: 0", 20);
		add(scoreText);
	}

	function spawnCoin():Void
	{
		var c = new FlxSprite(FlxG.random.float(0, FlxG.width - 16), FlxG.random.float(40, FlxG.height - 16));
		c.makeGraphic(16, 16, FlxColor.YELLOW);
		coins.add(c);
	}

	override public function update(elapsed:Float)
	{
		super.update(elapsed);

		player.acceleration.set(0, 0);
		var accel = 1400.0;
		if (FlxG.keys.anyPressed([LEFT, A]))
			player.acceleration.x = -accel;
		if (FlxG.keys.anyPressed([RIGHT, D]))
			player.acceleration.x = accel;
		if (FlxG.keys.anyPressed([UP, W]))
			player.acceleration.y = -accel;
		if (FlxG.keys.anyPressed([DOWN, S]))
			player.acceleration.y = accel;

		// Mouse ou toque: o jogador acelera em direção ao ponto pressionado.
		if (FlxG.mouse.pressed)
		{
			var dx = FlxG.mouse.x - (player.x + player.width / 2);
			var dy = FlxG.mouse.y - (player.y + player.height / 2);
			var len = Math.sqrt(dx * dx + dy * dy);
			if (len > 4)
			{
				player.acceleration.x = dx / len * accel;
				player.acceleration.y = dy / len * accel;
			}
		}

		player.x = FlxMath.bound(player.x, 0, FlxG.width - player.width);
		player.y = FlxMath.bound(player.y, 0, FlxG.height - player.height);

		FlxG.overlap(player, coins, collectCoin);
	}

	function collectCoin(p:FlxSprite, coin:FlxSprite):Void
	{
		coin.kill();
		score++;
		scoreText.text = "Moedas: " + score;
		spawnCoin();
	}
}
"#;

const GITIGNORE: &str = "export/\nbuilds/\n.hxide/\n";

const README: &str = "# {{NAME}}\n\nProjeto HaxeFlixel criado no HaxeFlixel IDE.\n\n- `source/` código Haxe\n- `assets/` imagens, sons, fontes\n- `Project.xml` configuração do Lime\n- `.github/workflows/build.yml` seu workflow de build (Windows/Android) via GitHub Actions\n";

fn fill(s: &str, name: &str) -> String {
    s.replace("{{NAME}}", name).replace("{{PKG}}", &package_for(name))
}

/// Lista (caminho relativo, conteúdo) do modelo.
pub fn files(template: &str, name: &str) -> Vec<(String, String)> {
    let play = if template == "blank" { BLANK_PLAYSTATE } else { STARTER_PLAYSTATE };
    vec![
        ("Project.xml".into(), fill(PROJECT_XML, name)),
        ("source/Main.hx".into(), fill(MAIN_HX, name)),
        ("source/PlayState.hx".into(), fill(play, name)),
        ("assets/.gitkeep".into(), String::new()),
        (".gitignore".into(), GITIGNORE.into()),
        ("README.md".into(), fill(README, name)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_names() {
        assert_eq!(package_for("Meu-Jogo"), "com.hxide.meu_jogo");
        assert_eq!(package_for("2048"), "com.hxide.g2048");
    }

    #[test]
    fn project_xml_filled() {
        let f = files("starter", "Meu-Jogo");
        let xml = &f.iter().find(|(p, _)| p == "Project.xml").unwrap().1;
        assert!(xml.contains("title=\"Meu-Jogo\""));
        assert!(xml.contains("package=\"com.hxide.meu_jogo\""));
        assert!(!xml.contains("{{"));
    }
}

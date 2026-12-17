import haxe.io.Bytes;
import sys.io.File;

/**
	Leitor mínimo de métricas TrueType em Haxe puro. (Patch do HaxeFlixel IDE)
	Substitui `Font.fromFile` nas ferramentas do Lime para que o build HTML5
	funcione sem `lime.ndll` (que não existe para Android/ARM64).
**/
class TtfMetrics
{
	public var ascender:Int = 800;
	public var descender:Int = -200;
	public var height:Int = 1000;
	public var numGlyphs:Int = 256;
	public var underlinePosition:Int = -100;
	public var underlineThickness:Int = 50;
	public var unitsPerEM:Int = 1000;
	public var name:String = null;

	public function new(path:String)
	{
		try
		{
			var b = File.getBytes(path);
			parse(b);
		}
		catch (e:Dynamic) {}
	}

	static function u16(b:Bytes, p:Int):Int return (b.get(p) << 8) | b.get(p + 1);
	static function s16(b:Bytes, p:Int):Int { var v = u16(b, p); return v >= 0x8000 ? v - 0x10000 : v; }
	static function u32(b:Bytes, p:Int):Int return (u16(b, p) << 16) | u16(b, p + 2);

	function parse(b:Bytes):Void
	{
		var base = 0;
		if (b.getString(0, 4) == "ttcf") base = u32(b, 12);
		var n = u16(b, base + 4);
		var tables = new Map<String, Int>();
		for (i in 0...n)
		{
			var e = base + 12 + i * 16;
			tables.set(b.getString(e, 4), u32(b, e + 8));
		}
		if (tables.exists("head")) unitsPerEM = u16(b, tables.get("head") + 18);
		var lineGap = 0;
		if (tables.exists("hhea"))
		{
			var p = tables.get("hhea");
			ascender = s16(b, p + 4);
			descender = s16(b, p + 6);
			lineGap = s16(b, p + 8);
		}
		height = ascender - descender + lineGap;
		if (tables.exists("maxp")) numGlyphs = u16(b, tables.get("maxp") + 4);
		if (tables.exists("name"))
		{
			var p = tables.get("name");
			var count = u16(b, p + 2);
			var strOff = p + u16(b, p + 4);
			for (i in 0...count)
			{
				var r = p + 6 + i * 12;
				var platform = u16(b, r), nameId = u16(b, r + 6), len = u16(b, r + 8), off = u16(b, r + 10);
				if (nameId != 1) continue;
				if (platform == 3 || platform == 0)
				{
					var sb = new StringBuf();
					var k = 0;
					while (k < len) { sb.addChar(u16(b, strOff + off + k)); k += 2; }
					name = sb.toString();
					break;
				}
				else if (platform == 1 && name == null) name = b.getString(strOff + off, len);
			}
		}
		if (tables.exists("post"))
		{
			var p = tables.get("post");
			underlinePosition = s16(b, p + 8);
			underlineThickness = s16(b, p + 10);
		}
	}
}

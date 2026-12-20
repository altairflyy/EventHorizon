# Rebuild the two shell resources from the GPU readback fixtures.
$ErrorActionPreference='Stop'
Add-Type -AssemblyName PresentationCore
Push-Location "$PSScriptRoot/.."
try{
 cargo test --lib hardware_preview -- --ignored
 if($LASTEXITCODE){throw 'GPU render'}
 New-Item assets -ItemType Directory -Force | Out-Null
 foreach($state in 'empty','full'){
 $sizes=16,24,32,48,64,96,128,256
 $dir=[IO.MemoryStream]::new()
 $w=[IO.BinaryWriter]::new($dir)
 $w.Write([byte[]](0,0,1,0,$sizes.Count,0))
 $data=[IO.MemoryStream]::new()
 foreach($n in $sizes){
 $pixels=[IO.File]::ReadAllBytes("$PWD/target/$state-$n.bmp")
 $img=[Windows.Media.Imaging.BitmapSource]::Create($n,$n,96,96,[Windows.Media.PixelFormats]::Bgra32,$null,[byte[]]$pixels[54..($pixels.Length-1)],4*$n)
 $png=[Windows.Media.Imaging.PngBitmapEncoder]::new()
 $png.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($img))
 $start=$data.Position
 $tmp=[IO.MemoryStream]::new()
 $png.Save($tmp)
 $tmp.WriteTo($data)
 $w.Write([byte[]](($n%256),($n%256),0,0,1,0,32,0))
 $w.Write([int]($data.Position-$start))
 $w.Write([int](6+16*$sizes.Count+$start))
 }
 $data.WriteTo($dir)
 [IO.File]::WriteAllBytes("$PWD/assets/$state.ico",$dir.ToArray())
 }
}finally{Pop-Location}

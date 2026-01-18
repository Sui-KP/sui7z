import 'dart:ffi';
import 'dart:io';
import 'dart:isolate';
import 'package:ffi/ffi.dart';
typedef NativeD = Int32 Function(Pointer<Utf8>, Pointer<Utf8>);
typedef NativeDP = Int32 Function(Pointer<Utf8>, Pointer<Utf8>, Pointer<Utf8>);
typedef NativeC = Pointer<Void> Function(Pointer<Utf8>);
typedef NativeP = Int32 Function(Pointer<Void>, Pointer<Utf8>);
typedef NativeF = Int32 Function(Pointer<Void>);
final _lib = DynamicLibrary.open(Platform.isWindows ? 'sui7z.dll' : 'libsui7z.so');
final _dec = _lib.lookupFunction<NativeD, int Function(Pointer<Utf8>, Pointer<Utf8>)>('decompress_file');
final _decPw = _lib.lookupFunction<NativeDP, int Function(Pointer<Utf8>, Pointer<Utf8>, Pointer<Utf8>)>('decompress_file_with_password');
final _create = _lib.lookupFunction<NativeC, Pointer<Void> Function(Pointer<Utf8>)>('archive_writer_create');
final _setCfg = _lib.lookupFunction<NativeP, int Function(Pointer<Void>, Pointer<Utf8>)>('archive_writer_set_content_methods');
final _push = _lib.lookupFunction<NativeP, int Function(Pointer<Void>, Pointer<Utf8>)>('archive_writer_push_source_path');
final _finish = _lib.lookupFunction<NativeF, int Function(Pointer<Void>)>('archive_writer_finish');
String _arg(List<String> a, String f) {
  final idx = a.indexOf(f);
  return (idx != -1 && idx + 1 < a.length) ? a[idx + 1] : '';
}
void main(List<String> args) async {
  if (args.length < 2) return;
  final p = ReceivePort();
  await Isolate.spawn(_work, [args, p.sendPort]);
  final int res = await p.first;
  exit(res);
}
void _work(List<dynamic> m) {
  final List<String> a = m[0];
  final SendPort sPort = m[1];
  final cmd = a[0];
  using((Arena arena) {
    final pwd = _arg(a, '--passwd');
    final meth = _arg(a, '--method');
    final s = a[1].toNativeUtf8(allocator: arena);
    if (cmd == 'e') {
      final d = (a.length > 2 && !a[2].startsWith('-') ? a[2] : '.').toNativeUtf8(allocator: arena);
      final r = pwd.isEmpty 
          ? _dec(s, d) 
          : _decPw(s, d, pwd.toNativeUtf8(allocator: arena));
      sPort.send(r);
    } else if (cmd == 'c') {
      final d = a[2].toNativeUtf8(allocator: arena);
      final w = _create(d);
      if (w == nullptr) {
        sPort.send(1);
        return;
      }
      final cfgStr = "passwd:$pwd|method:${meth.isEmpty ? 'LZMA2:9' : meth}";
      _setCfg(w, cfgStr.toNativeUtf8(allocator: arena));
      _push(w, s);
      final res = _finish(w);
      sPort.send(res);
    }
  });
}
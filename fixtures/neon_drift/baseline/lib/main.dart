import 'dart:async';
import 'dart:math' as math;
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'game.dart';

void main() => runApp(const NeonDrift());

class NeonDrift extends StatelessWidget {
  const NeonDrift({super.key});
  @override
  Widget build(BuildContext context) => MaterialApp(
    title: 'NEON DRIFT',
    debugShowCheckedModeBanner: false,
    theme: ThemeData.dark(useMaterial3: true).copyWith(
      scaffoldBackgroundColor: const Color(0xff080b18),
      colorScheme: const ColorScheme.dark(primary: Color(0xff44f2e1),
        secondary: Color(0xfff64e83), surface: Color(0xff111b30))),
    home: const FlightScreen(),
  );
}

class FlightScreen extends StatefulWidget {
  const FlightScreen({super.key});
  @override
  State<FlightScreen> createState() => _FlightScreenState();
}

class _FlightScreenState extends State<FlightScreen> {
  final _game = RunnerGame();
  late final Timer _timer;
  final _focus = FocusNode();
  @override
  void initState() {
    super.initState();
    _timer = Timer.periodic(const Duration(milliseconds: 50), (_) {
      if (mounted && !_game.paused && !_game.gameOver) {
        setState(_game.step);
      }
    });
  }
  @override
  void dispose() {
    _timer.cancel();
    _focus.dispose();
    super.dispose();
  }

  void _left() => setState(_game.moveLeft);
  void _right() => setState(_game.moveRight);
  void _pause() => setState(_game.togglePause);
  void _restart() => setState(_game.restart);

  KeyEventResult _key(FocusNode node, KeyEvent event) {
    if (event is! KeyDownEvent) return KeyEventResult.ignored;
    final k = event.logicalKey;
    if (k == LogicalKeyboardKey.arrowLeft || k == LogicalKeyboardKey.keyA) {
      _left();
    } else if (k == LogicalKeyboardKey.arrowRight || k == LogicalKeyboardKey.keyD) {
      _right();
    } else if (k == LogicalKeyboardKey.space || k == LogicalKeyboardKey.escape) {
      _pause();
    } else if (k == LogicalKeyboardKey.keyR) {
      _restart();
    } else {
      return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }

  Widget _control(String text, IconData icon, VoidCallback? onPressed) =>
      OutlinedButton.icon(onPressed: onPressed, icon: Icon(icon),
        label: Text(text), style: OutlinedButton.styleFrom(
          foregroundColor: const Color(0xffb8fff8),
          backgroundColor: const Color(0xdf111b30),
          side: const BorderSide(color: Color(0xff2f656f)),
          padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 14)));

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: Focus(autofocus: true, focusNode: _focus, onKeyEvent: _key,
        child: SafeArea(
          child: Column(children: [
            Padding(padding: const EdgeInsets.fromLTRB(18, 12, 18, 9),
              child: Row(children: [
                const Expanded(child: Column(crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text('NEON', style: TextStyle(color: Color(0xff44f2e1),
                      fontSize: 21, fontWeight: FontWeight.w900, letterSpacing: 4)),
                    Text('DRIFT', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w800,
                      letterSpacing: 6)),
                  ])),
                _Stat('ENERGY', '${_game.score}'.padLeft(4, '0'), const Color(0xff44f2e1)),
                const SizedBox(width: 16),
                _Stat('SHIELDS', '${_game.lives}/3', const Color(0xfff64e83)),
              ])),
            Expanded(child: Stack(fit: StackFit.expand, children: [
              GestureDetector(
                onHorizontalDragEnd: (d) {
                  final velocity = d.primaryVelocity ?? 0;
                  if (velocity < 0) _left();
                  if (velocity > 0) _right();
                },
                onTapUp: (details) {
                  final width = context.size?.width ?? 400;
                  if (details.localPosition.dx < width / 2) {_left();}
                  else {_right();}
                },
                child: CustomPaint(painter: TrackPainter(_game), size: Size.infinite),
              ),
              Positioned(top: 12, left: 20, right: 20,
                child: Row(mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  children: [
                    Text('SECTOR 01', style: TextStyle(fontSize: 10,
                      color: Colors.white.withOpacity(.65), letterSpacing: 2)),
                    Text('FLIGHT  ${(_game.tick / 20).floor()}s',
                      style: TextStyle(fontSize: 10, color: Colors.white.withOpacity(.65),
                        letterSpacing: 2)),
                  ])),
              if (_game.gameOver || _game.paused)
                Center(child: Container(
                  constraints: const BoxConstraints(maxWidth: 320),
                  margin: const EdgeInsets.all(24), padding: const EdgeInsets.all(24),
                  decoration: BoxDecoration(color: const Color(0xee0b1224),
                    border: Border.all(color: const Color(0xff44f2e1)),
                    borderRadius: BorderRadius.circular(22)),
                  child: Column(mainAxisSize: MainAxisSize.min, children: [
                    Text(_game.gameOver ? 'FLIGHT LOST' : 'PAUSED',
                      style: const TextStyle(fontSize: 26, fontWeight: FontWeight.w900,
                        letterSpacing: 2)),
                    const SizedBox(height: 8),
                    Text('Energy collected: ${_game.score}'),
                    const SizedBox(height: 16),
                    FilledButton(onPressed: _game.gameOver ? _restart : _pause,
                      child: Text(_game.gameOver ? 'Restart' : 'Resume')),
                  ]),
                )),
            ])),
            Padding(padding: const EdgeInsets.fromLTRB(12, 10, 12, 12),
              child: Wrap(alignment: WrapAlignment.center, spacing: 8, runSpacing: 8,
                children: [
                  _control('Left', Icons.arrow_back, _game.paused || _game.gameOver ? null : _left),
                  _control(_game.paused ? 'Resume' : 'Pause',
                    _game.paused ? Icons.play_arrow : Icons.pause,
                    _game.gameOver ? null : _pause),
                  _control('Right', Icons.arrow_forward, _game.paused || _game.gameOver ? null : _right),
                  _control('Restart', Icons.refresh, _restart),
                ])),
            const Padding(padding: EdgeInsets.only(bottom: 12),
              child: Text('ARROWS / A D   •   SWIPE TO STEER   •   SPACE TO PAUSE',
                textAlign: TextAlign.center,
                style: TextStyle(fontSize: 9, letterSpacing: 1.1, color: Color(0xff8296ac)))),
          ]),
        )),
    );
  }
}

class _Stat extends StatelessWidget {
  const _Stat(this.label, this.value, this.color);
  final String label, value;
  final Color color;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.end, children: [
      Text(label, style: const TextStyle(fontSize: 10, color: Color(0xff8296ac),
        letterSpacing: 1.5)),
      Text(value, style: TextStyle(fontSize: 23, color: color, fontWeight: FontWeight.w800)),
    ]);
}

class V3 {
  const V3(this.x, this.y, this.z);
  final double x, y, z;
}

class TrackPainter extends CustomPainter {
  TrackPainter(this.game);
  final RunnerGame game;
  late Size _size;
  double get focal => math.min(_size.width * .76, _size.height * 1.15);
  double get horizon => _size.height * .25;
  Offset project(V3 p) {
    final depth = math.max(.2, p.z + 5.5);
    return Offset(_size.width / 2 + p.x * focal / depth,
      horizon + (2.5 - p.y) * focal / depth);
  }

  void polygon(Canvas c, List<V3> points, Color color, {Color? outline}) {
    final path = Path()..addPolygon(points.map(project).toList(), true);
    c.drawPath(path, Paint()..color = color);
    if (outline != null) {
      c.drawPath(path, Paint()..color = outline..style = PaintingStyle.stroke..strokeWidth = 1.2);
    }
  }
  void line(Canvas c, V3 a, V3 b, Color color, [double width = 1]) {
    c.drawLine(project(a), project(b), Paint()..color = color..strokeWidth = width);
  }

  void box3d(Canvas c, double x, double y, double z,
    double w, double h, double d, Color fill, Color glow) {
    final x0 = x-w/2, x1 = x+w/2, y0 = y, y1 = y+h, z0 = z, z1 = z+d;
    final a = V3(x0,y0,z0), b = V3(x1,y0,z0), e = V3(x0,y1,z0), f = V3(x1,y1,z0);
    final g = V3(x0,y1,z1), j = V3(x1,y1,z1);
    polygon(c,[e,f,j,g],Color.lerp(fill, Colors.white,.28)!,outline: glow);
    if (x > 0) {
      polygon(c,[a,e,g,V3(x0,y0,z1)],Color.lerp(fill,Colors.black,.38)!,outline: glow);
    } else {
      polygon(c,[b,f,j,V3(x1,y0,z1)],Color.lerp(fill,Colors.black,.38)!,outline: glow);
    }
    polygon(c,[a,b,f,e],fill,outline: glow);
  }

  @override
  void paint(Canvas canvas, Size size) {
    _size=size;
    canvas.clipRect(Offset.zero & size);
    final bg = Paint()..shader=const LinearGradient(begin: Alignment.topCenter,
      end: Alignment.bottomCenter, colors:[Color(0xff070917),Color(0xff142b45),
      Color(0xff090e1f)]).createShader(Offset.zero & size);
    canvas.drawRect(Offset.zero & size,bg);
    final glow = Paint()..shader=RadialGradient(colors:[const Color(0xff2e7b86).withOpacity(.4),
      Colors.transparent]).createShader(Rect.fromCircle(center: Offset(size.width/2,horizon),radius:size.width*.55));
    canvas.drawRect(Offset.zero & size,glow);
    final star=Paint()..color=const Color(0xff83c6df).withOpacity(.42);
    final rng=math.Random(94);
    for(int i=0;i<65;i++) {
      canvas.drawCircle(Offset(rng.nextDouble()*size.width,rng.nextDouble()*horizon),i%7==0?1.4:.6,star);
    }
    // Three-dimensional track plane plus two walls.
    polygon(canvas,[const V3(-3.3,0,-3),const V3(3.3,0,-3),
      const V3(3.3,0,75), const V3(-3.3,0,75)],const Color(0xff121e35));
    for(final x in [-3.3,3.3]){
      polygon(canvas,[V3(x,0,-3),V3(x,3.6,-3),V3(x,3.6,75),V3(x,0,75)],
        const Color(0xff0b1729).withOpacity(.65));
      line(canvas,V3(x,.03,-3),V3(x,.03,75),const Color(0xff44f2e1),2);
    }
    for (int i=14;i>=0;i--) {
      final z=i*5.0-(game.tick%5);
      if(z < -2.8) continue;
      line(canvas,V3(-3.3,0,z),V3(3.3,0,z),const Color(0xff244157),1);
      for (final x in [-1.1,1.1]) {
        line(canvas,V3(x,0,z),V3(x,0,z+2.7),const Color(0xff6aa1b3),1.5);
      }
      if(i%2==0){
        final color=const Color(0xff45e4d7).withOpacity(.23);
        line(canvas,V3(-3.3,0,z),V3(-3.3,3.6,z),color,1.5);
        line(canvas,V3(3.3,0,z),V3(3.3,3.6,z),color,1.5);
        line(canvas,V3(-3.3,3.6,z),V3(3.3,3.6,z),color,1.5);
      }
    }
    // Sort by world depth, so nearer geometry is composited last.
    final objects = [...game.objects]..sort((a,b)=>b.z.compareTo(a.z));
    for(final object in objects){
      final x=(object.lane-1)*2.2;
      if(object.obstacle){
        box3d(canvas,x,0,object.z,1.7,1.25,1.1,
          const Color(0xff9f254e),const Color(0xffff7297));
        line(canvas,V3(x-.55,.65,object.z-.01),V3(x+.55,.65,object.z-.01),
          const Color(0xffffbdcd),2);
      }else{
        box3d(canvas,x,.38,object.z,.68,.75,.65,
          const Color(0xff118f9a),const Color(0xff6dfff1));
      }
    }
    final x=(game.lane-1)*2.2;
    final shadow=project(V3(x,0,0.5));
    canvas.drawOval(Rect.fromCenter(center:shadow,width:focal*.25,height:focal*.06),
      Paint()..color=const Color(0xff000000).withOpacity(.55)..maskFilter=const MaskFilter.blur(BlurStyle.normal,7));
    for(final side in [-1,1]){
      final exhaust=project(V3(x+side*.45,.24,-.30));
      canvas.drawCircle(exhaust,focal*.024,Paint()..color=const Color(0xff44f2e1)
        ..maskFilter=const MaskFilter.blur(BlurStyle.normal,8));
      box3d(canvas,x+side*.56,.18,0, .35,.25,.85,
        const Color(0xff265675),const Color(0xff44f2e1));
    }
    polygon(canvas,[V3(x-.75,.45,0),V3(x+.75,.45,0),V3(x,.45,1.8)],
      const Color(0xffd4eaf0),outline:const Color(0xff44f2e1));
    polygon(canvas,[V3(x-.75,.45,0),V3(x+.75,.45,0),V3(x+.50,.18,0),V3(x-.50,.18,0)],
      const Color(0xff23425a),outline:const Color(0xff44f2e1));
    polygon(canvas,[V3(x-.26,.48,.45),V3(x+.26,.48,.45),V3(x,.65,1.27)],
      const Color(0xff22566e),outline:const Color(0xff84fff0));
  }
  @override
  bool shouldRepaint(covariant TrackPainter oldDelegate) => true;
}

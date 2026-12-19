import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'game.dart';

void main() => runApp(
  MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ThemeData(
      colorScheme: ColorScheme.fromSeed(
        seedColor: Colors.cyan,
        brightness: Brightness.dark,
      ),
    ),
    home: const Drift(),
  ),
);

class Drift extends StatefulWidget {
  const Drift({super.key});
  @override
  State<Drift> createState() => _DriftState();
}

class _DriftState extends State<Drift> {
  final sim = RunnerGame();
  late final Timer timer;
  @override
  void initState() {
    super.initState();
    timer = Timer.periodic(const Duration(milliseconds: 50), (_) {
      if (sim.flying) setState(sim.step);
    });
  }

  @override
  void dispose() {
    timer.cancel();
    super.dispose();
  }

  Widget button(String name, VoidCallback action) =>
      OutlinedButton(onPressed: () => setState(action), child: Text(name));
  @override
  Widget build(BuildContext context) => CallbackShortcuts(
    bindings: {
      for (final key in [LogicalKeyboardKey.keyA, LogicalKeyboardKey.arrowLeft])
        SingleActivator(key): () => setState(sim.moveLeft),
      for (final key in [
        LogicalKeyboardKey.keyD,
        LogicalKeyboardKey.arrowRight,
      ])
        SingleActivator(key): () => setState(sim.moveRight),
    },
    child: Focus(
      autofocus: true,
      child: Scaffold(
        body: SafeArea(
          child: Column(
            children: [
              Padding(
                padding: const EdgeInsets.all(16),
                child: Wrap(
                  spacing: 18,
                  children: [
                    const Text(
                      'NEON DRIFT',
                      style: TextStyle(
                        fontWeight: FontWeight.w900,
                        letterSpacing: 2,
                      ),
                    ),
                    Text('Score ${sim.score}'),
                    Text('Lives ${sim.lives}'),
                  ],
                ),
              ),
              Expanded(
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    CustomPaint(painter: FlightView(sim)),
                    if (!sim.flying)
                      Center(
                        child: Text(
                          sim.paused ? 'Paused' : 'Game over',
                          style: Theme.of(context).textTheme.headlineLarge,
                        ),
                      ),
                  ],
                ),
              ),
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 8),
                child: Wrap(
                  spacing: 6,
                  children: [
                    button('Left', sim.moveLeft),
                    button('Right', sim.moveRight),
                    button(sim.paused ? 'Resume' : 'Pause', sim.togglePause),
                    button('Restart', sim.restart),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    ),
  );
}

class FlightView extends CustomPainter {
  FlightView(this.sim);
  final RunnerGame sim;
  @override
  void paint(Canvas canvas, Size size) {
    final brush = Paint();
    Offset screen(double x, double y, double z) {
      final scale = 6 / (6 + z);
      return Offset(
        size.width * (.5 + x * .24 * scale),
        size.height * (.40 + y * .3 * scale),
      );
    }

    void polygon(List<Offset> points, Color color) {
      canvas.drawPath(
        Path()..addPolygon(points, true),
        brush
          ..style = PaintingStyle.fill
          ..color = color,
      );
    }

    canvas.drawColor(const Color(0xff070e20), BlendMode.src);
    for (double z = 48 - sim.tick % 4; z >= 0; z -= 4) {
      final points = [
        screen(-2, 1.9, z),
        screen(-2, -1, z),
        screen(-1, -1.6, z),
        screen(1, -1.6, z),
        screen(2, -1, z),
        screen(2, 1.9, z),
      ];
      canvas.drawPath(
        Path()..addPolygon(points, true),
        brush
          ..style = PaintingStyle.stroke
          ..color = const Color(0xff355781),
      );
    }
    for (final x in [-1.5, -.5, .5, 1.5]) {
      canvas.drawLine(
        screen(x, 1.9, 0),
        screen(x, 1.9, 52),
        brush..color = Colors.tealAccent,
      );
    }
    final ordered = sim.objects.toList()
      ..sort((left, right) => right.z.compareTo(left.z));
    for (final object in ordered) {
      final x = object.lane - 1.0, z = object.z;
      if (object.obstacle) {
        polygon([
          screen(x - .42, .65, z),
          screen(x + .42, .65, z),
          screen(x + .42, 1.6, z),
          screen(x - .42, 1.6, z),
        ], const Color(0xffef426f));
        polygon([
          screen(x - .42, .65, z),
          screen(x - .42, .65, z + 2),
          screen(x + .42, .65, z + 2),
          screen(x + .42, .65, z),
        ], const Color(0xffff91af));
      } else {
        polygon([
          screen(x, .65, z),
          screen(x + .3, 1.1, z),
          screen(x, 1.55, z),
          screen(x - .3, 1.1, z),
        ], Colors.cyanAccent);
      }
    }
    final lane = sim.lane - 1.0;
    polygon([
      screen(lane, 1.1, 1),
      screen(lane + .42, 1.8, 0),
      screen(lane, 1.55, 0),
      screen(lane - .42, 1.8, 0),
    ], Colors.white);
    polygon([
      screen(lane, 1.2, 1),
      screen(lane + .12, 1.52, 0),
      screen(lane - .12, 1.52, 0),
    ], Colors.deepPurpleAccent);
  }

  @override
  bool shouldRepaint(FlightView oldDelegate) => true;
}

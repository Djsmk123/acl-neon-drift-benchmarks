import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'game.dart';

void main() =>
    runApp(MaterialApp(theme: ThemeData.dark(), home: const Circuit()));

class Circuit extends StatefulWidget {
  const Circuit({super.key});
  @override
  State<Circuit> createState() => _CircuitState();
}

class _CircuitState extends State<Circuit> {
  final game = RunnerGame();
  late final Timer clock;
  final focus = FocusNode();
  @override
  void initState() {
    super.initState();
    clock = Timer.periodic(const Duration(milliseconds: 50), (_) {
      if (!game.paused && !game.gameOver) setState(game.step);
    });
  }

  @override
  void dispose() {
    clock.cancel();
    focus.dispose();
    super.dispose();
  }

  Widget control(String label, VoidCallback action) =>
      OutlinedButton(onPressed: () => setState(action), child: Text(label));
  @override
  Widget build(BuildContext context) => Scaffold(
    backgroundColor: const Color(0xff0a0b19),
    body: SafeArea(
      child: KeyboardListener(
        focusNode: focus,
        autofocus: true,
        onKeyEvent: (event) {
          if (event is! KeyDownEvent) return;
          if ([
            LogicalKeyboardKey.keyA,
            LogicalKeyboardKey.arrowLeft,
          ].contains(event.logicalKey))
            setState(game.moveLeft);
          if ([
            LogicalKeyboardKey.keyD,
            LogicalKeyboardKey.arrowRight,
          ].contains(event.logicalKey))
            setState(game.moveRight);
        },
        child: Column(
          children: [
            Padding(
              padding: const EdgeInsets.all(12),
              child: Wrap(
                spacing: 20,
                children: [
                  const Text(
                    'NEON DRIFT',
                    style: TextStyle(
                      letterSpacing: 3,
                      fontWeight: FontWeight.bold,
                    ),
                  ),
                  Text('Score ${game.score}'),
                  Text('Lives ${game.lives}'),
                ],
              ),
            ),
            Expanded(
              child: Stack(
                fit: StackFit.expand,
                children: [
                  CustomPaint(painter: Tunnel(game)),
                  if (game.paused || game.gameOver)
                    Center(
                      child: Text(
                        game.gameOver ? 'Game over' : 'Paused',
                        style: const TextStyle(fontSize: 36),
                      ),
                    ),
                ],
              ),
            ),
            Wrap(
              spacing: 8,
              children: [
                control('Left', game.moveLeft),
                control('Right', game.moveRight),
                control(game.paused ? 'Resume' : 'Pause', game.togglePause),
                control('Restart', game.restart),
              ],
            ),
          ],
        ),
      ),
    ),
  );
}

class Tunnel extends CustomPainter {
  Tunnel(this.game);
  final RunnerGame game;
  @override
  void paint(Canvas canvas, Size size) {
    Offset project(double x, double y, double z) => Offset(
      size.width * (.5 + x * 2 / (z + 8)),
      size.height * (.43 + y * 2 / (z + 8)),
    );
    final brush = Paint()..color = const Color(0xff267377);
    for (double depth = 2 - game.tick % 2; depth < 50; depth += 2) {
      final rect = Rect.fromPoints(
        project(-2, -1.6, depth),
        project(2, 1.9, depth),
      );
      canvas.drawRect(rect, brush..style = PaintingStyle.stroke);
    }
    for (final edge in [-1.5, -.5, .5, 1.5]) {
      canvas.drawLine(project(edge, 1.9, 0), project(edge, 1.9, 48), brush);
    }
    brush.style = PaintingStyle.fill;
    final ordered = [...game.objects]..sort((a, b) => b.z.compareTo(a.z));
    for (final item in ordered) {
      final x = item.lane - 1.0;
      final box = Rect.fromPoints(
        project(x - .36, .74, item.z),
        project(x + .36, 1.5, item.z),
      );
      brush.color = item.obstacle
          ? const Color(0xffff425d)
          : const Color(0xff50f5ee);
      if (item.obstacle) {
        canvas.drawRect(box, brush);
      } else {
        canvas.drawOval(box, brush);
      }
    }
    final x = game.lane - 1.0;
    final tip = project(x, 1.20, 0),
        left = project(x - .40, 1.85, 0),
        right = project(x + .40, 1.85, 0);
    canvas.drawPath(
      Path()
        ..moveTo(tip.dx, tip.dy)
        ..lineTo(left.dx, left.dy)
        ..lineTo(right.dx, right.dy)
        ..close(),
      brush..color = const Color(0xfff9baff),
    );
  }

  @override
  bool shouldRepaint(Tunnel oldDelegate) => true;
}

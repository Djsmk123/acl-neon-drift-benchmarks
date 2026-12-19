import 'dart:io';
import 'package:flutter/material.dart';
import 'package:neon_drift/main.dart' as game;

List<Element> tree(Element root) {
  final elements = <Element>[root];
  root.visitChildren((child) => elements.addAll(tree(child)));
  return elements;
}

Future<void> main() async {
  try {
    game.main();
    final binding = WidgetsBinding.instance;
    await binding.endOfFrame;
    for (final label in ['Left', 'Right', 'Pause', 'Resume', 'Restart']) {
      final elements = tree(binding.rootElement!);
      final text = elements.firstWhere((element) =>
          element.widget is Text && (element.widget as Text).data == label &&
          element.findAncestorWidgetOfExactType<OutlinedButton>() != null);
      final button = text.findAncestorWidgetOfExactType<OutlinedButton>();
      if (button?.onPressed == null) throw StateError('Inactive control: $label');
      button!.onPressed!();
      await binding.endOfFrame;
    }
    stdout.writeln('SMOKE PASS: rendered Left Right Pause Resume Restart');
    exit(0);
  } catch (error, stack) {
    stderr.writeln('$error\n$stack');
    exit(1);
  }
}

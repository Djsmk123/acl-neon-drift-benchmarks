import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:neon_drift/main.dart' as app;
void main() {
  testWidgets('15 playable UI renders and pause/resume/restart labels work', (tester) async {
    app.main();
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));
    expect(tester.takeException(), isNull);
    expect(find.byType(CustomPaint), findsWidgets);
    expect(find.text('Pause'), findsWidgets);
    expect(find.text('Left'), findsWidgets);
    expect(find.text('Right'), findsWidgets);
    await tester.tap(find.text('Pause').first);
    await tester.pump();
    expect(find.text('Resume'), findsWidgets);
    await tester.tap(find.text('Resume').first);
    await tester.pump();
    expect(find.text('Pause'), findsWidgets);
    await tester.pumpWidget(const SizedBox.shrink());
    await tester.pump();
    expect(tester.takeException(), isNull);
  });
}

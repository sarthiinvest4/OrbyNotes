import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../theme/orby_theme.dart';

class OrbyBrandMark extends StatelessWidget {
  final double size;
  const OrbyBrandMark({super.key, this.size = 32});

  @override
  Widget build(BuildContext context) {
    return CustomPaint(
      size: Size.square(size),
      painter: _OrbitalPainter(),
    );
  }
}

class _OrbitalPainter extends CustomPainter {
  @override
  void paint(Canvas canvas, Size size) {
    final w = size.width;
    final h = size.height;
    final bgPaint = Paint()..color = OrbyTokens.darkBgSecondary;
    final borderPaint = Paint()
      ..color = OrbyTokens.darkBorder
      ..style = PaintingStyle.stroke
      ..strokeWidth = w * 0.04;
    final rect = RRect.fromRectAndRadius(Offset.zero & size, Radius.circular(w * 0.25));
    canvas.drawRRect(rect, bgPaint);
    canvas.drawRRect(rect, borderPaint);

    final ringRect = Rect.fromCenter(center: Offset(w / 2, h / 2), width: w * 0.62, height: h * 0.34);
    for (final entry in [
      (-28 * math.pi / 180, OrbyTokens.primaryBlue),
      (28 * math.pi / 180, OrbyTokens.electricCyan),
    ]) {
      canvas.save();
      canvas.translate(w / 2, h / 2);
      canvas.rotate(entry.$1);
      canvas.translate(-w / 2, -h / 2);
      canvas.drawOval(
        ringRect,
        Paint()
          ..color = entry.$2
          ..style = PaintingStyle.stroke
          ..strokeWidth = w * 0.06,
      );
      canvas.restore();
    }

    canvas.drawCircle(Offset(w / 2, h / 2), w * 0.095, Paint()..color = OrbyTokens.darkTextPrimary);
    canvas.drawCircle(Offset(w * 0.74, h * 0.36), w * 0.05, Paint()..color = OrbyTokens.electricCyan);
  }

  @override
  bool shouldRepaint(covariant CustomPainter oldDelegate) => false;
}

class OrbyMetricCard extends StatelessWidget {
  final String label;
  final String value;
  final String subtitle;
  final IconData icon;

  const OrbyMetricCard({
    super.key,
    required this.label,
    required this.value,
    required this.subtitle,
    required this.icon,
  });

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    return Card(
      margin: const EdgeInsets.only(bottom: 10),
      child: Padding(
        padding: const EdgeInsets.all(14),
        child: Row(
          children: [
            Container(
              width: 44,
              height: 44,
              decoration: BoxDecoration(
                color: cs.primary.withValues(alpha: 0.14),
                borderRadius: BorderRadius.circular(10),
              ),
              child: Icon(icon, color: cs.primary),
            ),
            const SizedBox(width: 12),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(label, style: Theme.of(context).textTheme.labelMedium),
                  Text(value,
                      style: Theme.of(context)
                          .textTheme
                          .titleLarge
                          ?.copyWith(fontWeight: FontWeight.bold)),
                  Text(subtitle, style: Theme.of(context).textTheme.bodySmall),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class OrbyStatusBadge extends StatelessWidget {
  final String text;
  final Color color;
  const OrbyStatusBadge({super.key, required this.text, required this.color});

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      decoration: BoxDecoration(
        color: color.withValues(alpha: 0.15),
        borderRadius: BorderRadius.circular(999),
      ),
      child: Text(
        text,
        style: TextStyle(color: color, fontSize: 11.5, fontWeight: FontWeight.w600),
      ),
    );
  }
}

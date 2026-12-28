#import <AppKit/AppKit.h>

// Draw in points at each scale so Finder can choose a native Retina rendition.
static BOOL writePNG(NSString *path, NSSize size, int scale, void (^draw)(void)) {
    NSBitmapImageRep *bitmap = [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL
        pixelsWide:size.width * scale pixelsHigh:size.height * scale bitsPerSample:8
        samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSCalibratedRGBColorSpace
        bytesPerRow:0 bitsPerPixel:0];
    bitmap.size = size;
    NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithBitmapImageRep:bitmap];
    draw();
    NSGraphicsContext.currentContext = nil;
    NSData *png = [bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
    return [png writeToFile:path atomically:YES];
}

static void label(NSString *text, NSSize canvas, CGFloat top, NSFont *font, CGFloat opacity) {
    NSColor *ink = [NSColor colorWithSRGBRed:0.04 green:0.04 blue:0.09 alpha:opacity];
    NSDictionary *attrs = @{NSFontAttributeName:font, NSForegroundColorAttributeName:ink};
    NSSize size = [text sizeWithAttributes:attrs];
    [text drawAtPoint:NSMakePoint(round((canvas.width - size.width) / 2), canvas.height - top - size.height)
        withAttributes:attrs];
}

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc != 2) return 2;
        NSString *stage = @(argv[1]);
        NSImage *app = [[NSImage alloc] initWithContentsOfFile:
            [stage stringByAppendingPathComponent:@"Togok.app/Contents/Resources/icon.icns"]];
        NSImage *drive = [[NSImage alloc] initWithContentsOfFile:@"assets/dmg-drive.svg"];
        NSImage *paper = [[NSImage alloc] initWithContentsOfFile:@"assets/dmg-background.svg"];
        if (!app || !drive || !paper) return 1;

        NSString *set = [stage stringByAppendingPathComponent:@"disk.iconset"];
        if (![NSFileManager.defaultManager createDirectoryAtPath:set
                withIntermediateDirectories:NO attributes:nil error:NULL]) return 1;
        for (int scale = 1; scale <= 2; scale++) {
            NSString *suffix = scale == 1 ? @"" : @"@2x";
            NSString *background = [NSString stringWithFormat:@"%@/background%@.png", stage, suffix];
            if (!writePNG(background, paper.size, scale, ^{
                [paper drawInRect:NSMakeRect(0, 0, paper.size.width, paper.size.height)];
                label(@"Install Togok", paper.size, 36, [NSFont systemFontOfSize:30 weight:NSFontWeightBold], 1);
                label(@"Drag Togok to the Applications folder.", paper.size, 81, [NSFont systemFontOfSize:16], 0.73);
            })) return 1;

            for (NSNumber *points in @[@16, @32, @128, @256, @512]) {
                CGFloat n = points.doubleValue;
                NSString *path = [NSString stringWithFormat:@"%@/icon_%@x%@%@.png", set, points, points, suffix];
                if (!writePNG(path, NSMakeSize(n, n), scale, ^{
                    [drive drawInRect:NSMakeRect(0, 0, n, n)];
                    [app drawInRect:NSMakeRect(n * 0.15, n * 0.225, n * 0.70, n * 0.70)];
                })) return 1;
            }
        }
        return 0;
    }
}

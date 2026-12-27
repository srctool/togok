#import <AppKit/AppKit.h>

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc != 4) return 2;
        NSImage *vector = [[NSImage alloc] initWithContentsOfFile:@(argv[1])];
        if (!vector) return 1;
        NSInteger pixels = atoi(argv[2]);
        NSBitmapImageRep *bitmap = [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL
            pixelsWide:pixels pixelsHigh:pixels bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES
            isPlanar:NO colorSpaceName:NSCalibratedRGBColorSpace bytesPerRow:0 bitsPerPixel:0];
        NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithBitmapImageRep:bitmap];
        [vector drawInRect:NSMakeRect(0, 0, pixels, pixels) fromRect:NSZeroRect
            operation:NSCompositingOperationCopy fraction:1.0];
        NSGraphicsContext.currentContext = nil;
        NSData *png = [bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        return [png writeToFile:@(argv[3]) atomically:YES] ? 0 : 1;
    }
}

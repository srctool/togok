#import <AppKit/AppKit.h>

@interface TogokMenuTarget : NSObject
@property NSInteger choice;
@end

@implementation TogokMenuTarget
- (void)choose:(NSMenuItem *)item {
    self.choice = item.tag;
}
@end

// Copy titles now, then enter AppKit's menu loop after GPUI finishes dispatching
// the mouse event. Never call back into the GPUI window from that nested loop.
void togok_menu(const char *const *titles, size_t count, void *context,
                void (*finish)(void *, size_t)) {
    NSEvent *event = NSApp.currentEvent;
    NSView *view = event.window.contentView;
    NSMenu *menu = [[NSMenu alloc] initWithTitle:@""];
    TogokMenuTarget *target = [TogokMenuTarget new];
    for (size_t i = 0; i < count; i++) {
        if (!titles[i]) {
            [menu addItem:NSMenuItem.separatorItem];
            continue;
        }
        NSString *title = [NSString stringWithUTF8String:titles[i]];
        NSMenuItem *item = [menu addItemWithTitle:title action:@selector(choose:) keyEquivalent:@""];
        item.target = target;
        item.tag = i + 1;
    }
    dispatch_async(dispatch_get_main_queue(), ^{
        if (view.window.isVisible) {
            [NSMenu popUpContextMenu:menu withEvent:event forView:view];
        }
        finish(context, target.choice);
    });
}

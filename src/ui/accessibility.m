#import <AppKit/AppKit.h>
#include <stdbool.h>

bool togok_reduce_motion(void) {
    return NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
}

// GPUI writes "enter" as the key equivalent, which AppKit does not understand.
void togok_menu_return(void) {
    for (NSMenuItem *menu in NSApp.mainMenu.itemArray) {
        for (NSMenuItem *item in menu.submenu.itemArray) {
            if ([item.keyEquivalent isEqualToString:@"enter"]) item.keyEquivalent = @"\r";
        }
    }
}

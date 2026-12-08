using Microsoft.UI.Xaml;

namespace SpaceReclaimer.App;

/// <summary>应用入口。单窗口、单页（三栏布局）。</summary>
public partial class App : Application
{
    private Window? _window;

    public App()
    {
        InitializeComponent();
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        _window = new MainWindow();
        _window.Activate();
    }
}

// HNH Launcher : l'apparence et les petites fabriques d'éléments. Un soir sur une côte :
// fond indigo, panneaux de verre sombre au fin liseré dégradé, accents néon (rose vif,
// orange chaud, un peu de cyan), titres en Bahnschrift condensé (une police de Windows).
// Tout est dessiné ici, avec des formes et des dégradés : aucune image n'est chargée.
// Pas de XAML compilé : les styles sont lus d'un texte au démarrage.
//
// Lisibilité d'abord : le texte courant est clair sur verre sombre (rapport de contraste
// d'au moins 4,5 pour 1, mesuré par les aperçus), jamais de blanc pur sur une couleur vive,
// et un état (bon, limite, bloque) se reconnaît à sa forme et à ses mots, pas à sa seule
// couleur.
using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Effects;
using System.Windows.Shapes;

namespace Hnh
{
    static class Ui
    {
        public const double LargeurNav = 232;       // la colonne des pages
        public const double Retrait = 28;           // d'une pastille d'état au texte qui la suit

        const string Xaml = @"
<ResourceDictionary xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'>
  <SolidColorBrush x:Key='Fond' Color='#0E0C1E'/>
  <LinearGradientBrush x:Key='Carte' StartPoint='0,0' EndPoint='0,1'>
    <GradientStop Color='#FC201C37' Offset='0'/>
    <GradientStop Color='#FC19162C' Offset='1'/>
  </LinearGradientBrush>
  <LinearGradientBrush x:Key='CarteDense' StartPoint='0,0' EndPoint='0,1'>
    <GradientStop Color='#FC251D42' Offset='0'/>
    <GradientStop Color='#FB18142B' Offset='1'/>
  </LinearGradientBrush>
  <LinearGradientBrush x:Key='BordCarte' StartPoint='0,0' EndPoint='1,1'>
    <GradientStop Color='#43F4AEEC' Offset='0'/>
    <GradientStop Color='#29F1CBFF' Offset='0.45'/>
    <GradientStop Color='#3BC293F7' Offset='1'/>
  </LinearGradientBrush>
  <SolidColorBrush x:Key='Volet' Color='#FE110F23'/>
  <SolidColorBrush x:Key='Bande' Color='#FB151326'/>
  <SolidColorBrush x:Key='Pastille' Color='#DB140C2C'/>
  <SolidColorBrush x:Key='Champ' Color='#FF2A2642'/>
  <SolidColorBrush x:Key='Creux' Color='#D10A0518'/>
  <SolidColorBrush x:Key='Bord' Color='#514762'/>
  <SolidColorBrush x:Key='Texte' Color='#FFF6F0'/>
  <SolidColorBrush x:Key='Doux' Color='#C3BCD3'/>
  <SolidColorBrush x:Key='Accent' Color='#FF91B7'/>
  <SolidColorBrush x:Key='Cyan' Color='#78EFDB'/>
  <SolidColorBrush x:Key='Bon' Color='#70E8C2'/>
  <SolidColorBrush x:Key='Alerte' Color='#FFCB82'/>
  <SolidColorBrush x:Key='Mauvais' Color='#FF8A7E'/>
  <SolidColorBrush x:Key='Encre' Color='#230F28'/>
  <SolidColorBrush x:Key='Voile' Color='#DB07031A'/>
  <SolidColorBrush x:Key='Eclat' Color='#1FFFFFFF'/>
  <LinearGradientBrush x:Key='Neon' StartPoint='0,0' EndPoint='1,0'>
    <GradientStop Color='#FF61AB' Offset='0'/>
    <GradientStop Color='#FF8871' Offset='0.6'/>
    <GradientStop Color='#FFC96B' Offset='1'/>
  </LinearGradientBrush>
  <LinearGradientBrush x:Key='NeonDebout' StartPoint='0,0' EndPoint='0,1'>
    <GradientStop Color='#FF61AB' Offset='0'/>
    <GradientStop Color='#FFA45C' Offset='1'/>
  </LinearGradientBrush>
  <LinearGradientBrush x:Key='Trait' StartPoint='0,0' EndPoint='1,0'>
    <GradientStop Color='#78EFDB' Offset='0'/>
    <GradientStop Color='#FF61AB' Offset='1'/>
  </LinearGradientBrush>
  <LinearGradientBrush x:Key='Filet' StartPoint='0,0' EndPoint='1,0'>
    <GradientStop Color='#B3FF5FAE' Offset='0'/>
    <GradientStop Color='#3BC293F7' Offset='0.5'/>
    <GradientStop Color='#3362E4FF' Offset='1'/>
  </LinearGradientBrush>
  <LinearGradientBrush x:Key='FiletDebout' StartPoint='0,0' EndPoint='0,1'>
    <GradientStop Color='#4D62E4FF' Offset='0'/>
    <GradientStop Color='#80FF5FAE' Offset='0.3'/>
    <GradientStop Color='#40FFA45C' Offset='0.7'/>
    <GradientStop Color='#1AC9B6FF' Offset='1'/>
  </LinearGradientBrush>
  <LinearGradientBrush x:Key='OngletChoisi' StartPoint='0,0' EndPoint='1,0'>
    <GradientStop Color='#60FF5098' Offset='0'/>
    <GradientStop Color='#2FFF5A98' Offset='0.7'/>
    <GradientStop Color='#19FF5FAE' Offset='1'/>
  </LinearGradientBrush>

  <Style x:Key='Focus'>
    <Setter Property='Control.Template'><Setter.Value><ControlTemplate>
      <Rectangle Margin='-3' RadiusX='11' RadiusY='11' Stroke='#78EFDB' StrokeThickness='2' SnapsToDevicePixels='True'/>
    </ControlTemplate></Setter.Value></Setter>
  </Style>

  <ControlTemplate x:Key='ModeleBouton' TargetType='Button'>
    <Grid x:Name='g' RenderTransformOrigin='0.5,0.5'>
      <Grid.RenderTransform><ScaleTransform/></Grid.RenderTransform>
      <Border Background='{TemplateBinding Background}' BorderBrush='{TemplateBinding BorderBrush}' BorderThickness='{TemplateBinding BorderThickness}' CornerRadius='10' SnapsToDevicePixels='True'/>
      <Border x:Name='lueur' CornerRadius='10' Background='{StaticResource Eclat}' Opacity='0' IsHitTestVisible='False'/>
      <ContentPresenter Margin='{TemplateBinding Padding}' HorizontalAlignment='Center' VerticalAlignment='Center'/>
    </Grid>
    <ControlTemplate.Triggers>
      @Bouton@
      <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
    </ControlTemplate.Triggers>
  </ControlTemplate>

  <ControlTemplate x:Key='ModeleJouer' TargetType='Button'>
    <Grid x:Name='g' RenderTransformOrigin='0.5,0.5'>
      <Grid.RenderTransform><ScaleTransform/></Grid.RenderTransform>
      <Border Background='{TemplateBinding Background}' CornerRadius='14' SnapsToDevicePixels='True'/>
      <Border CornerRadius='14' IsHitTestVisible='False'>
        <Border.Background>
          <LinearGradientBrush StartPoint='0,0' EndPoint='0,1'>
            <GradientStop Color='#52FFFFFF' Offset='0'/>
            <GradientStop Color='#00FFFFFF' Offset='0.6'/>
          </LinearGradientBrush>
        </Border.Background>
      </Border>
      <Border x:Name='lueur' CornerRadius='14' Background='{StaticResource Eclat}' Opacity='0' IsHitTestVisible='False'/>
      <StackPanel Orientation='Horizontal' HorizontalAlignment='Center' VerticalAlignment='Center' Margin='{TemplateBinding Padding}'>
        <Path Data='M0,0 L14,8.5 L0,17 Z' Fill='{TemplateBinding Foreground}' VerticalAlignment='Center' Margin='0,0,13,0'/>
        <ContentPresenter VerticalAlignment='Center'/>
      </StackPanel>
    </Grid>
    <ControlTemplate.Triggers>
      @Bouton@
      <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
    </ControlTemplate.Triggers>
  </ControlTemplate>

  <Style TargetType='Button'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='Background' Value='{StaticResource Champ}'/>
    <Setter Property='BorderBrush' Value='{StaticResource Bord}'/>
    <Setter Property='BorderThickness' Value='1'/>
    <Setter Property='Padding' Value='16,7'/>
    <Setter Property='FontSize' Value='14'/>
    <Setter Property='MinHeight' Value='36'/>
    <Setter Property='Margin' Value='0,0,10,8'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='HorizontalAlignment' Value='Left'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource Focus}'/>
    <Setter Property='Template' Value='{StaticResource ModeleBouton}'/>
  </Style>

  <Style x:Key='Principal' TargetType='Button' BasedOn='{StaticResource {x:Type Button}}'>
    <Setter Property='Background' Value='{StaticResource Neon}'/>
    <Setter Property='BorderThickness' Value='0'/>
    <Setter Property='Padding' Value='18,8'/>
    <Setter Property='Foreground' Value='{StaticResource Encre}'/>
    <Setter Property='FontWeight' Value='SemiBold'/>
  </Style>

  <Style x:Key='Jouer' TargetType='Button' BasedOn='{StaticResource Principal}'>
    <Setter Property='FontFamily' Value='Bahnschrift, Segoe UI'/>
    <Setter Property='FontStretch' Value='Condensed'/>
    <Setter Property='FontWeight' Value='Bold'/>
    <Setter Property='FontSize' Value='25'/>
    <Setter Property='MinWidth' Value='196'/>
    <Setter Property='MinHeight' Value='52'/>
    <Setter Property='Padding' Value='30,5,34,3'/>
    <Setter Property='Template' Value='{StaticResource ModeleJouer}'/>
  </Style>

  <Style x:Key='Danger' TargetType='Button' BasedOn='{StaticResource {x:Type Button}}'>
    <Setter Property='BorderBrush' Value='{StaticResource Mauvais}'/>
    <Setter Property='Foreground' Value='{StaticResource Mauvais}'/>
  </Style>

  <Style x:Key='Onglet' TargetType='RadioButton'>
    <Setter Property='Foreground' Value='{StaticResource Doux}'/>
    <Setter Property='FontSize' Value='14.5'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource Focus}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='RadioButton'>
        <Grid Margin='12,2'>
          <Border x:Name='b' Background='Transparent' CornerRadius='9'/>
          <Border x:Name='m' Width='3' CornerRadius='1.5' HorizontalAlignment='Left' Margin='0,8' Background='{StaticResource NeonDebout}' Visibility='Hidden'/>
          <DockPanel Margin='14,10,6,10'>
            <Path DockPanel.Dock='Left' Width='18' Height='18' Margin='0,1,10,0' VerticalAlignment='Top' Data='{Binding Tag, RelativeSource={RelativeSource TemplatedParent}}' Stroke='{TemplateBinding Foreground}' StrokeThickness='1.6' StrokeStartLineCap='Round' StrokeEndLineCap='Round' StrokeLineJoin='Round'/>
            <ContentPresenter VerticalAlignment='Center'/>
          </DockPanel>
        </Grid>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='b' Property='Background' Value='{StaticResource Eclat}'/></Trigger>
          <Trigger Property='IsChecked' Value='True'>
            <Setter TargetName='b' Property='Background' Value='{StaticResource OngletChoisi}'/>
            <Setter TargetName='m' Property='Visibility' Value='Visible'/>
            <Setter Property='Foreground' Value='{StaticResource Texte}'/>
          </Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style x:Key='Choix' TargetType='RadioButton'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='Margin' Value='0,0,10,10'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource Focus}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='RadioButton'>
        <Grid>
          <Border x:Name='b' Background='#14FFFFFF' BorderBrush='{StaticResource Bord}' BorderThickness='1' CornerRadius='10'/>
          <Border x:Name='s' BorderBrush='{StaticResource Neon}' BorderThickness='2' CornerRadius='10' Visibility='Hidden'/>
          <DockPanel Margin='15,13'>
            <Grid DockPanel.Dock='Left' Width='18' Height='18' Margin='0,2,12,0' VerticalAlignment='Top'>
              <Ellipse x:Name='o' Stroke='{StaticResource Doux}' StrokeThickness='1.5'/>
              <Ellipse x:Name='p' Margin='4.5' Fill='{StaticResource NeonDebout}' Visibility='Hidden'/>
            </Grid>
            <ContentPresenter/>
          </DockPanel>
        </Grid>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='b' Property='Background' Value='#26FFFFFF'/></Trigger>
          <Trigger Property='IsChecked' Value='True'>
            <Setter TargetName='s' Property='Visibility' Value='Visible'/>
            <Setter TargetName='p' Property='Visibility' Value='Visible'/>
            <Setter TargetName='o' Property='Stroke' Value='{StaticResource Accent}'/>
            <Setter TargetName='b' Property='Background' Value='#1FFF8FC4'/>
          </Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style TargetType='CheckBox'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='FontSize' Value='14.5'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='Margin' Value='0,0,0,10'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource Focus}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='CheckBox'>
        <DockPanel Background='Transparent'>
          <Grid DockPanel.Dock='Left' Width='20' Height='20' Margin='0,1,11,0' VerticalAlignment='Top'>
            <Border x:Name='c' CornerRadius='5' Background='{StaticResource Creux}' BorderBrush='{StaticResource Bord}' BorderThickness='1.5'/>
            <Border x:Name='n' CornerRadius='5' Background='{StaticResource Neon}' Visibility='Hidden'/>
            <Path x:Name='v' Data='M5,10.4 L8.6,13.8 L15,6' Stroke='#230F28' StrokeThickness='2.4' Visibility='Hidden' StrokeStartLineCap='Round' StrokeEndLineCap='Round' StrokeLineJoin='Round'/>
          </Grid>
          <ContentPresenter VerticalAlignment='Center'/>
        </DockPanel>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='c' Property='BorderBrush' Value='{StaticResource Accent}'/></Trigger>
          <Trigger Property='IsChecked' Value='True'>
            <Setter TargetName='n' Property='Visibility' Value='Visible'/>
            <Setter TargetName='v' Property='Visibility' Value='Visible'/>
          </Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style x:Key='Interrupteur' TargetType='CheckBox'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='FontSize' Value='14.5'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='Margin' Value='0,0,0,12'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource Focus}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='CheckBox'>
        <DockPanel Background='Transparent'>
          <Grid DockPanel.Dock='Right' Width='48' Height='27' Margin='18,0,0,0' VerticalAlignment='Center'>
            <Border x:Name='piste' CornerRadius='13.5' Background='{StaticResource Creux}' BorderBrush='{StaticResource Bord}' BorderThickness='1.5'/>
            <Border x:Name='allume' CornerRadius='13.5' Background='{StaticResource Neon}' Visibility='Hidden'/>
            <Ellipse x:Name='rond' Width='19' Height='19' Margin='4,0' HorizontalAlignment='Left' Fill='{StaticResource Doux}'/>
          </Grid>
          <ContentPresenter VerticalAlignment='Center'/>
        </DockPanel>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='piste' Property='BorderBrush' Value='{StaticResource Accent}'/></Trigger>
          <Trigger Property='IsChecked' Value='True'>
            <Setter TargetName='allume' Property='Visibility' Value='Visible'/>
            <Setter TargetName='rond' Property='HorizontalAlignment' Value='Right'/>
            <Setter TargetName='rond' Property='Fill' Value='{StaticResource Encre}'/>
          </Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style x:Key='Tuile' TargetType='Button' BasedOn='{StaticResource {x:Type Button}}'>
    <Setter Property='Background' Value='#14FFFFFF'/>
    <Setter Property='Padding' Value='16,13'/>
    <Setter Property='Margin' Value='0'/>
    <Setter Property='HorizontalAlignment' Value='Stretch'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='Button'>
        <Grid x:Name='g' RenderTransformOrigin='0.5,0.5'>
          <Grid.RenderTransform><ScaleTransform/></Grid.RenderTransform>
          <Border Background='{TemplateBinding Background}' BorderBrush='{TemplateBinding BorderBrush}' BorderThickness='1' CornerRadius='12' SnapsToDevicePixels='True'/>
          <Border x:Name='lueur' CornerRadius='12' Background='{StaticResource Eclat}' Opacity='0' IsHitTestVisible='False'/>
          <DockPanel Margin='{TemplateBinding Padding}'>
            <Path DockPanel.Dock='Right' Margin='14,0,2,0' VerticalAlignment='Center' Data='{Binding Tag, RelativeSource={RelativeSource TemplatedParent}}' Stroke='{StaticResource Doux}' StrokeThickness='1.9' StrokeStartLineCap='Round' StrokeEndLineCap='Round' StrokeLineJoin='Round'/>
            <ContentPresenter VerticalAlignment='{TemplateBinding VerticalContentAlignment}'/>
          </DockPanel>
        </Grid>
        <ControlTemplate.Triggers>
          @Bouton@
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style x:Key='LigneListe' TargetType='ComboBoxItem'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='FontSize' Value='14'/>
    <Setter Property='Padding' Value='10,5,14,6'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='ComboBoxItem'>
        <Border x:Name='fond' CornerRadius='7' Background='Transparent' Padding='{TemplateBinding Padding}'><ContentPresenter/></Border>
        <ControlTemplate.Triggers>
          <Trigger Property='IsSelected' Value='True'><Setter TargetName='fond' Property='Background' Value='#40FF6FA5'/></Trigger>
          <Trigger Property='IsHighlighted' Value='True'><Setter TargetName='fond' Property='Background' Value='#33FFFFFF'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>
  <Style x:Key='Liste' TargetType='ComboBox'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='FontSize' Value='14'/>
    <Setter Property='MinHeight' Value='34'/>
    <Setter Property='MaxDropDownHeight' Value='340'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource Focus}'/>
    <Setter Property='ItemContainerStyle' Value='{StaticResource LigneListe}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='ComboBox'>
        <Grid x:Name='tout'>
          <ToggleButton Focusable='False' ClickMode='Press' IsChecked='{Binding IsDropDownOpen, RelativeSource={RelativeSource TemplatedParent}, Mode=TwoWay}'>
            <ToggleButton.Template>
              <ControlTemplate TargetType='ToggleButton'>
                <Border x:Name='bord' Background='#291D43' BorderBrush='#77658D' BorderThickness='1' CornerRadius='9'>
                  <Path HorizontalAlignment='Right' VerticalAlignment='Center' Margin='0,1,12,0' Data='M0,0 L4.5,4.5 L9,0' Stroke='{StaticResource Doux}' StrokeThickness='1.8' StrokeStartLineCap='Round' StrokeEndLineCap='Round' StrokeLineJoin='Round'/>
                </Border>
                <ControlTemplate.Triggers><Trigger Property='IsMouseOver' Value='True'><Setter TargetName='bord' Property='BorderBrush' Value='{StaticResource Accent}'/></Trigger></ControlTemplate.Triggers>
              </ControlTemplate>
            </ToggleButton.Template>
          </ToggleButton>
          <TextBlock Margin='12,0,30,1' VerticalAlignment='Center' IsHitTestVisible='False' TextTrimming='CharacterEllipsis' Text='{TemplateBinding Text}'/>
          <Popup x:Name='PART_Popup' Placement='Bottom' VerticalOffset='3' IsOpen='{TemplateBinding IsDropDownOpen}' AllowsTransparency='True' Focusable='False' PopupAnimation='Fade'>
            <Border MinWidth='{Binding ActualWidth, RelativeSource={RelativeSource TemplatedParent}}' MaxHeight='{TemplateBinding MaxDropDownHeight}' Background='#1D1433' BorderBrush='#77658D' BorderThickness='1' CornerRadius='10' Padding='4'>
              <ScrollViewer><ItemsPresenter/></ScrollViewer>
            </Border>
          </Popup>
        </Grid>
        <ControlTemplate.Triggers><Trigger Property='IsEnabled' Value='False'><Setter TargetName='tout' Property='Opacity' Value='0.5'/></Trigger></ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>
  <Style x:Key='Curseur' TargetType='Thumb'>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='Thumb'>
        <Ellipse Width='18' Height='18' Fill='{StaticResource Encre}' Stroke='{StaticResource Accent}' StrokeThickness='4'/>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>
  <Style x:Key='Glissiere' TargetType='RepeatButton'>
    <Setter Property='Focusable' Value='False'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='RepeatButton'>
        <Border Background='Transparent' Height='24'><Border Height='5' CornerRadius='2.5' Background='{TemplateBinding Background}' VerticalAlignment='Center'/></Border>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>
  <Style TargetType='Slider'>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='FocusVisualStyle' Value='{StaticResource Focus}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='Slider'>
        <Grid x:Name='tout' Background='Transparent' MinHeight='26'>
          <Track x:Name='PART_Track'>
            <Track.DecreaseRepeatButton><RepeatButton Style='{StaticResource Glissiere}' Background='{StaticResource Neon}' Command='{x:Static Slider.DecreaseLarge}'/></Track.DecreaseRepeatButton>
            <Track.Thumb><Thumb Style='{StaticResource Curseur}'/></Track.Thumb>
            <Track.IncreaseRepeatButton><RepeatButton Style='{StaticResource Glissiere}' Background='#2EFFFFFF' Command='{x:Static Slider.IncreaseLarge}'/></Track.IncreaseRepeatButton>
          </Track>
        </Grid>
        <ControlTemplate.Triggers><Trigger Property='IsEnabled' Value='False'><Setter TargetName='tout' Property='Opacity' Value='0.45'/></Trigger></ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style TargetType='ProgressBar'>
    <Setter Property='Height' Value='10'/>
    <Setter Property='Foreground' Value='{StaticResource Neon}'/>
    <Setter Property='Background' Value='{StaticResource Creux}'/>
    <Setter Property='BorderBrush' Value='{StaticResource Bord}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='ProgressBar'>
        <Grid>
          <Border x:Name='PART_Track' Background='{TemplateBinding Background}' BorderBrush='{TemplateBinding BorderBrush}' BorderThickness='1' CornerRadius='5'/>
          <Grid x:Name='PART_Indicator' HorizontalAlignment='Left'>
            <Border Background='{TemplateBinding Foreground}' CornerRadius='5'/>
            <Border x:Name='reflet' CornerRadius='5'/>
          </Grid>
        </Grid>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>

  <Style TargetType='ScrollBar'>
    <Setter Property='Width' Value='12'/>
    <Setter Property='Background' Value='Transparent'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='ScrollBar'>
        <Grid Background='{TemplateBinding Background}'>
          <Track x:Name='PART_Track' IsDirectionReversed='True'>
            <Track.Thumb><Thumb><Thumb.Template><ControlTemplate TargetType='Thumb'>
              <Border x:Name='t' Background='#70C9B6FF' CornerRadius='3' Margin='4,2,2,2'/>
              <ControlTemplate.Triggers>
                <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='t' Property='Background' Value='#B8C9B6FF'/></Trigger>
              </ControlTemplate.Triggers>
            </ControlTemplate></Thumb.Template></Thumb></Track.Thumb>
          </Track>
        </Grid>
      </ControlTemplate>
    </Setter.Value></Setter>
    <Style.Triggers>
      <Trigger Property='Orientation' Value='Horizontal'>
        <Setter Property='Width' Value='Auto'/>
        <Setter Property='Height' Value='12'/>
        <Setter Property='Template'><Setter.Value>
          <ControlTemplate TargetType='ScrollBar'>
            <Grid Background='{TemplateBinding Background}'>
              <Track x:Name='PART_Track'>
                <Track.Thumb><Thumb><Thumb.Template><ControlTemplate TargetType='Thumb'><Border Background='#70C9B6FF' CornerRadius='3' Margin='2,4,2,2'/></ControlTemplate></Thumb.Template></Thumb></Track.Thumb>
              </Track>
            </Grid>
          </ControlTemplate>
        </Setter.Value></Setter>
      </Trigger>
    </Style.Triggers>
  </Style>

  <Style TargetType='TextBox'>
    <Setter Property='Foreground' Value='{StaticResource Texte}'/>
    <Setter Property='Background' Value='{StaticResource Creux}'/>
    <Setter Property='BorderBrush' Value='{StaticResource Bord}'/>
    <Setter Property='BorderThickness' Value='1'/>
    <Setter Property='Padding' Value='9,6'/>
    <Setter Property='FontSize' Value='14'/>
    <Setter Property='MinHeight' Value='36'/>
    <Setter Property='CaretBrush' Value='{StaticResource Texte}'/>
    <Setter Property='SelectionBrush' Value='{StaticResource Accent}'/>
    <Setter Property='FocusVisualStyle' Value='{x:Null}'/>
    <Setter Property='Template'><Setter.Value>
      <ControlTemplate TargetType='TextBox'>
        <Border x:Name='b' Background='{TemplateBinding Background}' BorderBrush='{TemplateBinding BorderBrush}' BorderThickness='{TemplateBinding BorderThickness}' CornerRadius='10'>
          <ScrollViewer x:Name='PART_ContentHost' Margin='{TemplateBinding Padding}'/>
        </Border>
        <ControlTemplate.Triggers>
          <Trigger Property='IsKeyboardFocused' Value='True'><Setter TargetName='b' Property='BorderBrush' Value='{StaticResource Cyan}'/></Trigger>
        </ControlTemplate.Triggers>
      </ControlTemplate>
    </Setter.Value></Setter>
  </Style>
</ResourceDictionary>";

        // Ce que fait un bouton sous la souris et sous le doigt : un voile clair qui vient en
        // fondu, et un léger enfoncement. Sans les animations de Windows : les mêmes états, sans fondu.
        const string BoutonAnime = @"
      <Trigger Property='IsMouseOver' Value='True'>
        <Trigger.EnterActions><BeginStoryboard><Storyboard>
          <DoubleAnimation Storyboard.TargetName='lueur' Storyboard.TargetProperty='Opacity' To='1' Duration='0:0:0.12'/>
        </Storyboard></BeginStoryboard></Trigger.EnterActions>
        <Trigger.ExitActions><BeginStoryboard><Storyboard>
          <DoubleAnimation Storyboard.TargetName='lueur' Storyboard.TargetProperty='Opacity' To='0' Duration='0:0:0.22'/>
        </Storyboard></BeginStoryboard></Trigger.ExitActions>
      </Trigger>
      <Trigger Property='IsPressed' Value='True'>
        <Trigger.EnterActions><BeginStoryboard><Storyboard>
          <DoubleAnimation Storyboard.TargetName='g' Storyboard.TargetProperty='(UIElement.RenderTransform).(ScaleTransform.ScaleX)' To='0.97' Duration='0:0:0.07'/>
          <DoubleAnimation Storyboard.TargetName='g' Storyboard.TargetProperty='(UIElement.RenderTransform).(ScaleTransform.ScaleY)' To='0.97' Duration='0:0:0.07'/>
        </Storyboard></BeginStoryboard></Trigger.EnterActions>
        <Trigger.ExitActions><BeginStoryboard><Storyboard>
          <DoubleAnimation Storyboard.TargetName='g' Storyboard.TargetProperty='(UIElement.RenderTransform).(ScaleTransform.ScaleX)' To='1' Duration='0:0:0.16'/>
          <DoubleAnimation Storyboard.TargetName='g' Storyboard.TargetProperty='(UIElement.RenderTransform).(ScaleTransform.ScaleY)' To='1' Duration='0:0:0.16'/>
        </Storyboard></BeginStoryboard></Trigger.ExitActions>
      </Trigger>";

        const string BoutonFixe = @"
      <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='lueur' Property='Opacity' Value='1'/></Trigger>
      <Trigger Property='IsPressed' Value='True'><Setter TargetName='lueur' Property='Background' Value='#3DFFFFFF'/></Trigger>";

        static ResourceDictionary theme;

        // Lit les styles ; « anime » : avec les fondus des boutons.
        public static ResourceDictionary LireTheme(bool anime)
        {
            return (ResourceDictionary)XamlReader.Parse(Xaml.Replace("@Bouton@", anime ? BoutonAnime : BoutonFixe).Replace('\'', '"'));
        }

        public static ResourceDictionary Theme
        {
            get { return theme ?? (theme = LireTheme(Ambiance.Permises)); }
        }

        public static Brush B(string cle) { return (Brush)Theme[cle]; }
        public static Style S(string cle) { return (Style)Theme[cle]; }
        public static readonly FontFamily Police = new FontFamily("Segoe UI");
        public static readonly FontFamily Mono = new FontFamily("Consolas");
        // Les titres : Bahnschrift, livrée avec Windows, en étroit ; à défaut, la police courante.
        public static readonly FontFamily Titres = new FontFamily("Bahnschrift, Segoe UI");

        static Color Teinte(string cle)
        {
            var b = B(cle) as SolidColorBrush;
            return b != null ? b.Color : Colors.White;
        }

        // La même couleur, plus ou moins transparente.
        static Brush Leger(string cle, double part)
        {
            var b = new SolidColorBrush(Teinte(cle)) { Opacity = part };
            b.Freeze();
            return b;
        }

        public static TextBlock Txt(string texte, double taille = 14.5, string couleur = "Texte", bool gras = false)
        {
            var t = new TexteHnh { Text = texte ?? "", FontSize = taille, Foreground = B(couleur), TextWrapping = TextWrapping.Wrap, LineHeight = Math.Round(taille * 1.45) };
            if (gras) t.FontWeight = FontWeights.SemiBold;
            return t;
        }

        // Un texte en Bahnschrift étroit (les titres).
        public static TextBlock Etroit(string texte, double taille, string couleur = "Texte", bool gras = false)
        {
            return new TexteHnh
            {
                Text = texte ?? "", FontFamily = Titres, FontSize = taille, FontStretch = FontStretches.Condensed, FontWeight = gras ? FontWeights.Bold : FontWeights.SemiBold,
                Foreground = B(couleur), TextWrapping = TextWrapping.Wrap, LineHeight = Math.Round(taille * 1.16), LineStackingStrategy = LineStackingStrategy.BlockLineHeight
            };
        }

        // Le titre d'une page, en grandes capitales dégradées, posé sur le ciel du décor. Il tient
        // la hauteur du ciel : les cartes commencent sous l'horizon. « dessous » : ce qui
        // l'accompagne (une pastille de texte, des boutons).
        public static FrameworkElement Titre(string texte, params UIElement[] dessous)
        {
            var bloc = new StackPanel { VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, 40, 0, 0) };
            bloc.Children.Add(new Border { Width = 44, Height = 3, CornerRadius = new CornerRadius(1.5), Background = B("Trait"), HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(1, 0, 0, 7) });
            TextBlock t = Etroit(Langue.F(texte ?? "").ToUpper(Texte.Fr), 42, "Neon", true);
            t.HorizontalAlignment = HorizontalAlignment.Left;
            bloc.Children.Add(t);
            if (dessous != null) foreach (UIElement e in dessous) if (e != null) bloc.Children.Add(e);
            // (Le titre laisse la droite du ciel au soleil et aux palmiers.)
            var g = new Grid { MinHeight = Decor.Horizon + 2, Margin = new Thickness(0, 0, 0, 12) };
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(56, GridUnitType.Star) });
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(44, GridUnitType.Star) });
            g.Children.Add(bloc);
            return g;
        }

        public static TextBlock Section(string texte) { TextBlock t = Etroit(texte, 21); t.Margin = new Thickness(0, 0, 0, 8); return t; }

        public static TextBlock Note(string texte) { TextBlock t = Txt(texte, 14, "Doux"); t.Margin = new Thickness(0, 0, 0, 8); return t; }

        // Un court texte sur sa plaque sombre : lisible même posé sur le ciel.
        public static FrameworkElement Pastille(string texte)
        {
            return new Border
            {
                Background = B("Pastille"), CornerRadius = new CornerRadius(9), Padding = new Thickness(12, 5, 12, 6), Margin = new Thickness(0, 10, 0, 8),
                HorizontalAlignment = HorizontalAlignment.Left, Child = Txt(texte, 14, "Doux")
            };
        }

        // Le nom du launcher, en haut de la colonne des pages.
        public static FrameworkElement Logo(string nom, string dessous)
        {
            TextBlock t = Etroit(nom, 34, "Neon", true);
            t.HorizontalAlignment = HorizontalAlignment.Left;
            t.TextWrapping = TextWrapping.NoWrap;
            var p = new StackPanel();
            p.Children.Add(t);
            p.Children.Add(new Border { Width = 40, Height = 2, CornerRadius = new CornerRadius(1), Background = B("Trait"), HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(1, 3, 0, 8) });
            p.Children.Add(Txt(dessous, 13.5, "Doux"));
            return p;
        }

        public static T Marge<T>(this T e, double gauche, double haut, double droite, double bas) where T : FrameworkElement
        {
            e.Margin = new Thickness(gauche, haut, droite, bas);
            return e;
        }

        // Une carte : un panneau de verre sombre, au fin liseré dégradé, qui regroupe ce qui va ensemble.
        public static Border Carte(params UIElement[] contenu)
        {
            var p = new StackPanel();
            foreach (UIElement e in contenu) if (e != null) p.Children.Add(e);
            // (Pas de grand vide sous le dernier element : la carte a deja son bord interieur.)
            var bas = p.Children.Count == 0 ? null : p.Children[p.Children.Count - 1] as FrameworkElement;
            if (bas != null && bas.Margin.Bottom > 8) bas.Margin = new Thickness(bas.Margin.Left, bas.Margin.Top, bas.Margin.Right, 2);
            return new Border { Background = B("Carte"), BorderBrush = B("BordCarte"), BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(16), Padding = new Thickness(22, 17, 22, 12), Margin = new Thickness(0, 0, 0, 14), Child = p };
        }

        // La même carte, avec sur son bord gauche un trait de la couleur d'un état.
        public static FrameworkElement AvecBarre(Border carte, string couleur)
        {
            var g = new Grid { Margin = carte.Margin };
            carte.Margin = new Thickness(0);
            g.Children.Add(carte);
            g.Children.Add(new Rectangle { Width = 3, RadiusX = 1.5, RadiusY = 1.5, Fill = B(couleur), HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(0, 14, 0, 14), IsHitTestVisible = false });
            return g;
        }

        public static StackPanel Pile(params UIElement[] contenu)
        {
            var p = new StackPanel();
            foreach (UIElement e in contenu) if (e != null) p.Children.Add(e);
            return p;
        }

        // Des éléments côte à côte, qui passent à la ligne quand la place manque.
        public static WrapPanel Rangee(params UIElement[] contenu)
        {
            var p = new WrapPanel { Orientation = Orientation.Horizontal };
            foreach (UIElement e in contenu) if (e != null) p.Children.Add(e);
            return p;
        }

        // La même rangée, chaque élément centré en hauteur (à côté du grand bouton JOUER).
        public static WrapPanel RangeeCentree(params UIElement[] contenu)
        {
            WrapPanel p = Rangee(contenu);
            foreach (UIElement e in p.Children) { var f = e as FrameworkElement; if (f != null) f.VerticalAlignment = VerticalAlignment.Center; }
            return p;
        }

        public static Button Bouton(string texte, Action clic, string style = null, bool actif = true)
        {
            var b = new Button { Content = texte, IsEnabled = actif };
            if (style != null) b.Style = S(style);
            if (clic != null) b.Click += (s, e) => clic();
            return b;
        }

        // La lueur qui respire derrière le bouton JOUER : un rectangle flou, gardé en image
        // (le flou n'est calculé qu'une fois ; seule son opacité est animée, par l'ambiance).
        public static Grid HaloJouer()
        {
            var g = new Grid { IsHitTestVisible = false, Margin = new Thickness(-34, -26, -34, -26), CacheMode = new BitmapCache { RenderAtScale = 1 }, Opacity = 0.5 };
            g.Children.Add(new Rectangle { Margin = new Thickness(36, 30, 36, 24), RadiusX = 14, RadiusY = 14, Fill = B("Neon"), Effect = new BlurEffect { Radius = 24, KernelType = KernelType.Gaussian, RenderingBias = RenderingBias.Performance } });
            return g;
        }

        // Le grand bouton JOUER, sa lueur derrière lui (éteinte quand il n'est pas disponible).
        public static FrameworkElement BoutonJouer(string texte, Action clic, bool actif, FrameworkElement halo)
        {
            Button b = Bouton(texte, clic, "Jouer", actif);
            b.Margin = new Thickness(0);
            var g = new Grid { Margin = new Thickness(0, 0, 16, 10), HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top };
            if (halo != null)
            {
                var ancien = halo.Parent as Panel;
                if (ancien != null) ancien.Children.Remove(halo);
                halo.Visibility = actif ? Visibility.Visible : Visibility.Collapsed;
                g.Children.Add(halo);
            }
            g.Children.Add(b);
            return g;
        }

        // ---------- Les états : une forme par état, en plus de sa couleur ----------

        static readonly Geometry Coche = Forme("M4.7,9.5 L7.8,12.5 L13.5,6");
        public const double LongueurCoche = 12.2;       // la longueur du trait de la coche
        static readonly Geometry Croix = Forme("M6,6 L12,12 M12,6 L6,12");
        static readonly Geometry Triangle = Forme("M9,2.4 L16.5,15.2 L1.5,15.2 Z");
        static readonly Geometry Exclamation = Forme("M9,7.2 L9,10.7 M9,13 L9,13.1");

        static Geometry Forme(string trace)
        {
            Geometry g = Geometry.Parse(trace);
            g.Freeze();
            return g;
        }

        static Path Trace(Geometry forme, Brush couleur, double epaisseur)
        {
            return new Path { Data = forme, Stroke = couleur, StrokeThickness = epaisseur, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round, StrokeLineJoin = PenLineJoin.Round };
        }

        // Le dessin d'un état, dans un carré de « cote » : coche (bon), triangle d'attention
        // (limite, à savoir), croix (bloque, échec), anneau (neutre), anneau plein (en cours),
        // anneau pâle (à venir). Pour la coche, « Tag » est son trait (qui peut être tracé).
        public static FrameworkElement Icone(string couleur, double cote = 18)
        {
            var g = new Grid { Width = 18, Height = 18 };
            if (Math.Abs(cote - 18) > 0.01) g.LayoutTransform = new ScaleTransform(cote / 18, cote / 18);
            Brush c = B(couleur);
            switch (couleur)
            {
                case "Bon":
                    g.Children.Add(new Ellipse { Fill = Leger(couleur, 0.2) });
                    Path coche = Trace(Coche, c, 2);
                    g.Children.Add(coche);
                    g.Tag = coche;
                    break;
                case "Alerte":
                    g.Children.Add(new Path { Data = Triangle, Fill = Leger(couleur, 0.16), Stroke = c, StrokeThickness = 1.5, StrokeLineJoin = PenLineJoin.Round });
                    g.Children.Add(Trace(Exclamation, c, 1.9));
                    break;
                case "Mauvais":
                    g.Children.Add(new Ellipse { Fill = Leger(couleur, 0.2) });
                    g.Children.Add(Trace(Croix, c, 2));
                    break;
                case "Accent":
                    g.Children.Add(new Ellipse { Stroke = c, StrokeThickness = 1.6, Margin = new Thickness(1.5) });
                    g.Children.Add(new Ellipse { Fill = c, Margin = new Thickness(5.5) });
                    break;
                default:
                    g.Children.Add(new Ellipse { Stroke = c, StrokeThickness = 1.6, Margin = new Thickness(3.5) });
                    break;
            }
            return g;
        }

        // Une ligne précédée du dessin de son état.
        public static FrameworkElement Puce(string couleur, string texte, double taille = 14.5)
        {
            var d = new DockPanel { Margin = new Thickness(0, 0, 0, 7), LastChildFill = true };
            double cote = taille >= 15.5 ? 20 : 18;
            FrameworkElement icone = Icone(couleur, cote);
            icone.Margin = new Thickness(0, Math.Max(0, Math.Round((Math.Round(taille * 1.45) - cote) / 2)), Retrait - cote, 0);
            icone.VerticalAlignment = VerticalAlignment.Top;
            DockPanel.SetDock(icone, Dock.Left);
            d.Children.Add(icone);
            d.Children.Add(Txt(texte, taille));
            return d;
        }

        // Le titre d'un groupe d'états : son dessin, puis ses mots dans sa couleur. « Tag » : le dessin.
        public static FrameworkElement TitreEtat(string couleur, string texte)
        {
            var d = new DockPanel { Margin = new Thickness(0, 0, 0, 10), LastChildFill = true };
            FrameworkElement icone = Icone(couleur, 24);
            icone.Margin = new Thickness(0, 0, 10, 0);
            icone.VerticalAlignment = VerticalAlignment.Center;
            DockPanel.SetDock(icone, Dock.Left);
            d.Children.Add(icone);
            TextBlock t = Etroit(texte, 22, couleur);
            t.VerticalAlignment = VerticalAlignment.Center;
            d.Children.Add(t);
            d.Tag = icone;
            return d;
        }

        // Une ligne « nom : valeur », le nom en retrait de couleur douce.
        public static FrameworkElement Champ(string nom, string valeur, string couleur = "Texte")
        {
            var g = new Grid { Margin = new Thickness(0, 0, 0, 6) };
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(168) });
            g.ColumnDefinitions.Add(new ColumnDefinition());
            TextBlock n = Txt(nom, 14.5, "Doux");
            TextBlock v = Txt(valeur, 14.5, couleur);
            Grid.SetColumn(v, 1);
            g.Children.Add(n);
            g.Children.Add(v);
            return g;
        }

        // Un champ de saisie d'un dossier, qui prend la largeur disponible, avec ses boutons à droite.
        public static FrameworkElement Saisie(TextBox champ, params Button[] boutons)
        {
            var d = new DockPanel { Margin = new Thickness(0, 0, 0, 2), LastChildFill = true };
            var p = new StackPanel { Orientation = Orientation.Horizontal };
            foreach (Button b in boutons) { b.Margin = new Thickness(10, 0, 0, 8); p.Children.Add(b); }
            DockPanel.SetDock(p, Dock.Right);
            d.Children.Add(p);
            champ.Margin = new Thickness(0, 0, 0, 8);
            champ.VerticalContentAlignment = VerticalAlignment.Center;
            d.Children.Add(champ);
            return d;
        }

        // ---------- Les dessins des pages, dans la colonne de gauche ----------

        // (Un par page, dans l'ordre de VuePrincipale.NomsPages : maison, flèche vers un bac,
        // bouclier coché, pouls, curseurs, clavier, feuille, lignes, écran avec une flèche.)
        public static readonly Geometry[] IconesPages =
        {
            Forme("M2.8,9.4 L9,3.6 L15.2,9.4 M4.8,8 L4.8,14.8 L13.2,14.8 L13.2,8"),
            Forme("M9,2.8 L9,11 M5.6,7.8 L9,11.2 L12.4,7.8 M3.4,12.6 L3.4,15 L14.6,15 L14.6,12.6"),
            Forme("M9,2.4 L14.6,4.5 L14.6,8.8 C14.6,12.2 12.3,14.7 9,15.8 C5.7,14.7 3.4,12.2 3.4,8.8 L3.4,4.5 Z M6.5,9 L8.4,10.9 L11.7,7.2"),
            Forme("M2.2,9.6 L5.6,9.6 L7.5,4.8 L10.4,14 L12.3,9.6 L15.8,9.6"),
            Forme("M2.8,5.4 L4.4,5.4 M8.4,5.4 L15.2,5.4 M2.8,12.6 L9.6,12.6 M13.6,12.6 L15.2,12.6 M4.4,5.4 A2,2 0 1 0 8.4,5.4 A2,2 0 1 0 4.4,5.4 M9.6,12.6 A2,2 0 1 0 13.6,12.6 A2,2 0 1 0 9.6,12.6"),
            Forme("M2.4,5 L15.6,5 L15.6,13 L2.4,13 Z M4.8,7.6 L5,7.6 M7.6,7.6 L7.8,7.6 M10.4,7.6 L10.6,7.6 M13.2,7.6 L13.4,7.6 M5.8,10.4 L12.2,10.4"),
            Forme("M4.6,2.6 L10.8,2.6 L13.8,5.6 L13.8,15.4 L4.6,15.4 Z M10.8,2.6 L10.8,5.6 L13.8,5.6 M7,9 L11.4,9 M7,11.9 L11.4,11.9"),
            Forme("M3.2,5 L3.3,5 M6.4,5 L14.8,5 M3.2,9 L3.3,9 M6.4,9 L14.8,9 M3.2,13 L3.3,13 M6.4,13 L14.8,13"),
            Forme("M2.6,3.4 L15.4,3.4 L15.4,12 L2.6,12 Z M6.4,15 L11.6,15 M9,12 L9,15 M9,5 L9,10 M7,8 L9,10 L11,8")
        };
    }
}
